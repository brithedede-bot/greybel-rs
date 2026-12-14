use std::fmt::Write as _;

use greybel_bundler::{BuildError, Installer};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_transpiler::{BuildMode, UglifyOptions};

use crate::support::installer::{assert_reconstructed, char_count, scripts};
use crate::support::{auto_compiled, build, build_with, options, parse_errors};

#[test]
fn should_write_one_installer_for_a_small_project() {
    let output = build(options());

    let scripts = scripts(&output);

    let script = &scripts[0];
    let header = format!(
        "BUILD_DESTINATION=\"/root\";BUILD_RESOURCE_DESTINATION=\"{}\";BUILD_AUTO_COMPILE=0;s = get_shell;",
        output.destination.resources
    );

    assert_eq!(
        (
            scripts.len(),
            script.name.as_str(),
            script.code.starts_with(&header),
            script.code.ends_with(";d;")
        ),
        (1, "installer0.src", true, true)
    );
}

#[test]
fn should_escape_quotes_and_import_code_in_contents() {
    let output = build(options());

    let scripts = scripts(&output);

    let code = &scripts[0].code;

    assert!(
        code.contains("import\"+\"_\"+\"code(\"\"/root/lib/tool.src\"\")")
            && code.contains("\"\"\"\"\"\"quoted"),
        "{code}"
    );
}

#[test]
fn should_parse_the_installer_as_greyscript() {
    let output = build(auto_compiled(true));

    let scripts = scripts(&output);

    assert_eq!(parse_errors(&scripts[0].code), None);
}

#[test]
fn should_split_files_over_installers_within_max_chars() {
    let code = (0..400).fold(String::new(), |mut code, line| {
        let _ = writeln!(code, "print \"line {line}\"");

        code
    }) + "import_code(\"tool.src\")";
    let provider: MemoryProvider = [("/p/main.src", code.as_str()), ("/p/tool.src", "print 1")]
        .into_iter()
        .collect();
    let output = build_with(options(), &provider, &["/p/main.src"]).expect("builds");
    let results: Vec<_> = (2500..2600)
        .map(|max_chars| Installer::new(&output, max_chars).scripts().expect("fits"))
        .collect();

    for (offset, scripts) in results.iter().enumerate() {
        let max_chars = 2500 + offset;

        assert!(scripts.len() > 2, "max_chars {max_chars}");
        for script in scripts {
            assert!(
                char_count(&script.code) <= max_chars,
                "{} over {max_chars}",
                script.name
            );
            assert_eq!(
                parse_errors(&script.code),
                None,
                "{} at {max_chars}:\n{}",
                script.name,
                script.code
            );
        }
    }
}

#[test]
fn should_delete_every_installer_after_it_ran() {
    let code = "print \"x\"\n".repeat(400);
    let provider: MemoryProvider = [("/p/main.src", code.as_str())].into_iter().collect();
    let output = build_with(options(), &provider, &["/p/main.src"]).expect("builds");
    let scripts = Installer::new(&output, 2600).scripts().expect("fits");

    assert!(
        scripts
            .iter()
            .all(|script| script.code.ends_with(";d") || script.code.ends_with(";d;"))
    );
}

#[test]
fn should_append_auto_compile_to_the_last_installer() {
    let output = build(auto_compiled(false));

    let scripts = scripts(&output);

    let code = &scripts.last().expect("one").code;
    let file = format!("m(\"{}/main.src\",", output.destination.resources);

    assert!(
        code.contains("BUILD_AUTO_COMPILE=1")
            && code.contains(&file)
            && code.contains("rootFilePaths = [\"/main.src\"]"),
        "{code}"
    );
}

#[test]
fn should_refuse_max_chars_that_cannot_fit_the_header() {
    let output = build(options());
    let result = Installer::new(&output, 100).scripts();

    assert!(matches!(
        result,
        Err(BuildError::MaxCharsTooSmall { max_chars: 100, .. })
    ));
}

#[test]
fn should_fit_auto_compile_exactly_or_reject_the_limit() {
    for allow_import in [false, true] {
        let output = build(auto_compiled(allow_import));
        let mut footer_only = output.clone();
        footer_only.files.clear();
        let footer = &scripts(&footer_only)[0].code;
        let limit = char_count(footer);
        assert!(matches!(
            Installer::new(&output, limit - 1).scripts(),
            Err(BuildError::MaxCharsTooSmall { required_chars, .. }) if required_chars == limit
        ));

        let parts = Installer::new(&output, limit).scripts().expect("fits");
        assert!(parts.len() > 1);
        assert_reconstructed(&output, &parts, limit);
        assert_eq!(&parts.last().expect("footer").code, footer);
        assert!(footer.contains(&format!(
            "tmpDirectory = \"{}\"",
            output.destination.temporary_folder_name
        )));
        assert!(footer.contains(&format!("tmpFolder.path, {})", u8::from(allow_import))));
        assert_eq!(
            parts
                .iter()
                .filter(|part| part.code.contains("rootFilePaths = "))
                .count(),
            1
        );
    }
}

#[test]
fn should_encode_statement_breaks_after_transpilation() {
    let source = "texte = \"Bonjour¤Bienvenue¤Au revoir\"\ntexte = texte.replace(\"¤\",char(10))\nprint(texte)";
    let provider: MemoryProvider = [("/p/main.src", source)].into_iter().collect();
    for mode in [
        BuildMode::Default,
        BuildMode::Uglify(UglifyOptions::default()),
    ] {
        let mut settings = auto_compiled(true);
        settings.transpile.mode = mode;
        let output = build_with(settings, &provider, &["/p/main.src"]).expect("builds");
        let parts = Installer::new(&output, 80_000).scripts().expect("fits");
        assert!(parts[0].code.contains("\"+char(10)+\""));
        assert_reconstructed(&output, &parts, 80_000);
    }
}

#[test]
fn should_preserve_encoded_content_at_every_split_boundary() {
    let mut output = build(options());
    output.files.truncate(1);
    output.files[0].path = "lib/😀.src".into();
    output.files[0].code.clear();
    // The last semicolon can move to a separate footer installer.
    let overhead = char_count(&scripts(&output)[0].code) - 1;
    let empty = Installer::new(&output, overhead)
        .scripts()
        .expect("exact fit");
    assert_reconstructed(&output, &empty, overhead);

    output.files[0].code = "\n".into();
    let required = overhead + char_count("\"+char(10)+\"");
    assert!(matches!(
        Installer::new(&output, required - 1).scripts(),
        Err(BuildError::MaxCharsTooSmall { required_chars, .. }) if required_chars == required
    ));
    let exact = Installer::new(&output, required).scripts().expect("fits");
    assert_reconstructed(&output, &exact, required);

    output.files[0].code = "\né😀\"\"\r\n\rImPoRt_CoDe(\"./工具.src\")\n\n".repeat(2);
    for limit in overhead + 18..=overhead + 90 {
        let parts = Installer::new(&output, limit).scripts().expect("fits");
        assert!(parts.len() > 1);
        let encoded_import = "ImPoRt\"+\"_\"+\"CoDe(";
        assert_eq!(
            parts
                .iter()
                .map(|part| part.code.matches(encoded_import).count())
                .sum::<usize>(),
            2
        );
        assert_reconstructed(&output, &parts, limit);
    }
}

#[test]
fn should_quote_paths_before_compacting_the_templates() {
    let mut output = build(auto_compiled(true));
    output.destination.directory = "/root/a\r\nb".into();
    output.destination.resources = "/root/a\r\nb/tmp".into();
    output.files[0].path = "lib/é\"\n😀.src".into();
    output.entries[0].clone_from(&output.files[0].path);

    let parts = scripts(&output);
    assert_reconstructed(&output, &parts, Installer::DEFAULT_MAX_CHARS);
    assert!(
        parts[0]
            .code
            .contains("BUILD_DESTINATION=\"/root/a\"+char(13)+\"\"+char(10)+\"b\";")
    );
    assert!(
        parts[0]
            .code
            .contains("rootFilePaths = [\"/lib/é\"\"\"+char(10)+\"😀.src\"]")
    );
}
