# Tester le correctif des installateurs sous Windows x64

Le réglage `Replace` transforme les littéraux du programme source. Ensuite, le générateur encapsule le fichier transpilé entier dans un argument de `m`. C’est à cette étape que les séparateurs entre instructions devenaient des retours bruts dans une chaîne. Le générateur écrit désormais `"+char(10)+"` pour LF et `"+char(13)+"` pour CR. CRLF conserve les deux caractères, dans cet ordre. Chaque expression, chaque guillemet doublé et chaque appel masqué à `import_code(` reste indivisible. Le budget UTF-16 porte sur le texte encodé, en incluant les éléments fixes de chaque script.

## Obtenir le VSIX depuis un fork

1. Placer les changements, y compris `.github/workflows/vsix-win32-x64.yml`, sur la branche par défaut du fork. GitHub exige la présence du workflow sur cette branche pour afficher le bouton de lancement manuel.
2. Dans **Actions**, activer les workflows du fork si nécessaire. Choisir **Greybel VS Windows x64**, puis **Run workflow** et sélectionner la branche corrigée.
3. Une fois les deux tâches terminées, télécharger l’artefact **greybel-vs-win32-x64** et extraire le fichier VSIX du ZIP. L’artefact **native-win32-x64** contient uniquement les exécutables intermédiaires.

Le workflow teste le bundler et compile les programmes Windows sur Windows Server 2025. Ubuntu prépare le code TypeScript et WebAssembly, empaquette les exécutables Windows et vérifie la présence de `greybel-builder.exe`. Le workflow ne publie rien sur les places de marché et ne crée aucune release.

## Compiler localement

Installer Git pour Windows, Visual Studio Build Tools avec **Développement Desktop en C++** et le SDK Windows, puis Rust via rustup avec la chaîne stable MSVC x64. Utiliser un chemin court et lancer les commandes depuis la racine du dépôt corrigé dans Git Bash.

```bash
rustup default stable-x86_64-pc-windows-msvc
rustup component add clippy rustfmt
cargo test --locked --manifest-path greybel/rs/Cargo.toml -p greybel-bundler
cargo build --release --locked --manifest-path apps/rs/Cargo.toml -p greybel-builder-stdio -p greybel-cli
```

Les exécutables se trouvent dans `target/release`. Pour produire le VSIX, installer aussi Node.js 24 et exécuter les commandes suivantes. Git Bash fournit les utilitaires Unix utilisés par les scripts du dépôt, dont `cp`.

```bash
npm install --global pnpm@11.5.2
rustup target add wasm32-unknown-unknown x86_64-pc-windows-msvc
cargo install wasm-bindgen-cli --version 0.2.129 --locked
cargo reman install --language typescript
cargo reman run build --language typescript
cd apps/ts/greybel-vs
node scripts/package.cjs win32-x64
```

Le script compile les cinq exécutables natifs et dépose le VSIX dans `apps/ts/greybel-vs`. Les versions indiquées correspondent à cette révision du dépôt.

## Installer et vérifier

Dans VS Code, ouvrir **Extensions**, cliquer sur **…**, puis **Installer à partir du VSIX…** et choisir le fichier Windows x64. Si la même version officielle est déjà installée, utiliser PowerShell dans le dossier contenant le VSIX.

```powershell
$vsix = Get-ChildItem -File *win32-x64*.vsix | Sort-Object LastWriteTime -Descending | Select-Object -First 1
code --install-extension $vsix.FullName --force
```

Recharger la fenêtre de VS Code. La version reste 3.1.0. Pour vérifier le correctif, générer de nouveaux installateurs dans un dossier vide avec les réglages suivants, en vérifiant aussi les éventuelles surcharges de projet dans `greybel.json`.

```json
{
  "greybel.transpiler.buildType": "Default",
  "greybel.transpiler.multilineStrings": "Replace",
  "greybel.transpiler.installer.active": true,
  "greybel.transpiler.installer.maxChars": 80000,
  "greybel.autoCompile": true,
  "greybel.transpiler.installer.allowImport": false
}
```

Enregistrer ce programme dans `test_multiligne.src` puis lancer la commande de construction de Greybel.

```greyscript
texte = "Bonjour¤Bienvenue¤Au revoir"
texte = texte.replace("¤",char(10))
print(texte)
```

Vérifier que les instructions dans l’appel à `m` sont reliées par `"+char(10)+"`. Dans Grey Hack, compiler puis exécuter chaque installateur par ordre numérique à partir de zéro. Lancer ensuite `test_multiligne`. Les trois lignes attendues sont « Bonjour », « Bienvenue » et « Au revoir ». Refaire le contrôle avec `Uglify`. Pour un projet nécessitant des imports à l’exécution, activer `greybel.transpiler.installer.allowImport`.
