use greybel_bundler::{BuildOutput, Installer, InstallerScript};

/// Generates installer scripts for `output` using [`Installer::DEFAULT_MAX_CHARS`], panicking if they do not fit.
pub fn scripts(output: &BuildOutput) -> Vec<InstallerScript> {
    Installer::new(output, Installer::DEFAULT_MAX_CHARS)
        .scripts()
        .expect("fits")
}

pub fn char_count(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Read the subset of GreyScript expressions emitted for installer arguments.
fn argument(input: &mut &str) -> String {
    *input = input.strip_prefix('"').expect("opening quote");
    let mut value = String::new();
    loop {
        let (literal, rest) = input.split_once('"').expect("closing quote");
        value.push_str(literal);
        if let Some(tail) = rest.strip_prefix('"') {
            value.push('"');
            *input = tail;
        } else if let Some(tail) = rest.strip_prefix("+char(10)+\"") {
            value.push('\n');
            *input = tail;
        } else if let Some(tail) = rest.strip_prefix("+char(13)+\"") {
            value.push('\r');
            *input = tail;
        } else if let Some(tail) = rest.strip_prefix("+\"") {
            *input = tail;
        } else {
            *input = rest;
            return value;
        }
    }
}

pub fn assert_reconstructed(output: &BuildOutput, scripts: &[InstallerScript], limit: usize) {
    let mut files: Vec<(String, String)> = Vec::new();
    for (index, script) in scripts.iter().enumerate() {
        assert_eq!(script.name, format!("installer{index}.src"));
        assert!(char_count(&script.code) <= limit);
        assert!(!script.code.contains(['\r', '\n']));
        assert_eq!(super::parse_errors(&script.code), None);
        let mut code = script.code.as_str();
        while let Some((_, rest)) = code.split_once(";m(") {
            code = rest;
            let path = argument(&mut code);
            code = code.strip_prefix(',').expect("content separator");
            let text = argument(&mut code);
            if let Some(rest) = code.strip_prefix(",1)") {
                files.push((path, text));
                code = rest;
            } else {
                code = code.strip_prefix(",0)").expect("append flag");
                let (previous, content) = files.last_mut().expect("initial write");
                assert_eq!(*previous, path);
                content.push_str(&text);
            }
        }
    }
    let destination = if output.auto_compile.is_some() {
        &output.destination.resources
    } else {
        &output.destination.directory
    };
    assert_eq!(files.len(), output.files.len());
    for ((path, text), file) in files.iter().zip(&output.files) {
        assert_eq!(*path, format!("{destination}/{}", file.path));
        assert_eq!(*text, file.code, "{path}");
    }
}
