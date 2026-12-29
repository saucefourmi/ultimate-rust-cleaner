# UltimateRustCleaner

Application de bureau écrite en **Rust** (interface graphique avec `eframe` / `egui`) pour analyser, nettoyer et organiser ses fichiers en toute sécurité, avec interface en français.

## Fonctionnalités

- **Nettoyage** : détecte les fichiers temporaires de plus de 24 h et les caches courants (navigateurs, outils de développement, etc.), avec possibilité de vider la corbeille.
- **Doublons** : recherche les fichiers strictement identiques par empreinte cryptographique (`blake3`). Un exemplaire par groupe reste décoché par défaut pour éviter de tout supprimer par erreur.
- **Gros fichiers** : liste les fichiers dépassant une taille minimale (en Mo).
- **Fichiers oubliés** : recherche les fichiers non modifiés depuis un nombre de jours choisi.
- **Éléments vides** : détecte les fichiers vides, dossiers vides et liens symboliques cassés.
- **Développement** : repère les dossiers régénérables (`node_modules`, `target`, `venv`, `.venv`, `__pycache__`) uniquement lorsqu'ils appartiennent à un projet reconnu.
- **Analyse du disque** : calcule et trie la taille de chaque dossier et fichier d'un répertoire, avec navigation rapide.
- **Rangement** : trie les fichiers d'un dossier par catégorie (Images, Vidéos, Musique, Documents, Tableurs, Présentations, Archives, Installateurs, Code, Autres), avec option de tri par mois et **annulation du dernier rangement**.
- **Démarrage** : affiche les programmes lancés au démarrage en **consultation uniquement** (aucune modification du registre).
- **Destructeur** : suppression définitive avec écrasement préalable (réservé aux fichiers sélectionnés manuellement).
- **Export CSV** : exporte la liste des résultats au format CSV (compatible Excel, encodage UTF-8 avec BOM et séparateur `;`).

## Mesures de sécurité

- **Aperçu et confirmation obligatoires** avant toute suppression ou déplacement.
- **Envoi à la corbeille par défaut** (`trash`) pour toutes les opérations de nettoyage standard.
- **Protection des dossiers système** : les chemins relatifs, la racine du disque, le dossier utilisateur parent et les dossiers système critiques (`Windows`, `Program Files`, `/etc`, `/usr`, etc.) sont refusés.
- **Liens symboliques non suivis** lors des parcours de dossiers.
- **Aucune modification du registre Windows** (l'onglet Démarrage effectue uniquement une lecture).

## Installation

### Prérequis

- [Rust et Cargo](https://www.rust-lang.org/tools/install) (toolchain stable, édition 2024)
- Sous Windows : [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (charge de travail « Développement Desktop en C++ »)

### Compilation et lancement

```bash
git clone https://github.com/saucefourmi/ultimate-rust-cleaner.git
cd ultimate-rust-cleaner
cargo run --release
```

Pour générer uniquement l'exécutable optimisé :

```bash
cargo build --release
```

L'exécutable est créé dans `target/release/ultimate_rust_cleaner.exe` (sous Windows) ou `target/release/ultimate_rust_cleaner` (sous Linux/macOS).

## Utilisation

1. Lancez l'application (`cargo run --release` ou via l'exécutable généré).
2. Choisissez un onglet dans le menu de gauche.
3. Si l'onglet le demande, cliquez sur **Choisir un dossier** (par défaut : votre dossier *Téléchargements*).
4. Cliquez sur **Analyser** pour afficher l'aperçu des éléments détectés.
5. Vérifiez attentivement les cases cochées, puis cliquez sur le bouton d'action (**Mettre à la corbeille**, **Ranger la sélection**, etc.) et validez dans la fenêtre de confirmation.
6. Utilisez **Exporter en CSV** si vous souhaitez conserver un rapport des résultats.

## Tests

Les tests automatisés s'exécutent uniquement dans des dossiers temporaires dédiés et supprimés automatiquement en fin de test :

```bash
cargo fmt --check
cargo clippy --all-targets
cargo test
```

## Avertissements

- **Fermez vos navigateurs** (Chrome, Edge, Brave, Firefox) avant de nettoyer leurs caches.
- **Vérifiez toujours l'aperçu** avant de confirmer une action, même si les éléments sont envoyés à la corbeille par défaut.
- **Destructeur et Vider la corbeille** : ces deux actions sont **irréversibles**. De plus, l'écrasement de fichiers n'offre aucune garantie d'effacement sécurisé sur un SSD (en raison du *wear leveling*).
- Ce logiciel est fourni tel quel, sans garantie (voir le fichier [LICENSE](LICENSE)).

## Licence

Ce projet est distribué sous licence MIT. Consultez le fichier [LICENSE](LICENSE) pour plus de détails.
