# UltimateRustCleaner

Application de bureau écrite en **Rust** (`eframe` / `egui`) pour analyser, nettoyer et ranger vos fichiers sous Windows en toute sécurité. **100 % locale** : aucun envoi de données sur Internet et aucun « booster de RAM ».

## Nouveautés et fonctionnalités

- **Tableau de bord** : affiche l'espace disque disponible de chaque lecteur, l'espace récupérable estimé, la dernière action enregistrée et un bouton **Analyser maintenant**.
- **Interface moderne (Clair / Sombre — thème Claude Code Dark)** : menu latéral regroupé avec icônes vectorielles nettes, police monospace `Cascadia Mono`, badge et filtres de niveau de risque par fichier (**Facile · Sûr**, **Moyen · À vérifier**, **Dangereux**), guide débutant sur le tableau de bord et dans chaque onglet, bouton **Cocher uniquement les faciles**, recherche instantanée, tri (*Taille, Risque, Nom, Information, Date*), total de sélection affiché en permanence et bouton **Emplacement** (ouvre l'Explorateur Windows directement sur le fichier).
- **Analyses rapides en arrière-plan** : la fenêtre reste fluide pendant l'analyse, avec barre de progression, compteur d'éléments parcourus et bouton **Annuler**.
- **Nettoyage** *(Sûr)* : détecte les fichiers temporaires de plus de 24 h (en vérifiant l'activité récente des sous-dossiers) et les caches courants des navigateurs et outils de développement. Option pour vider la corbeille avec double confirmation.
- **Doublons** *(À vérifier)* : recherche ultra-rapide en **3 étapes** :
  1. comparaison de la taille,
  2. hash partiel (`blake3` sur le début et la fin du fichier),
  3. hash complet uniquement sur les fichiers candidats.
  Au moins un exemplaire par groupe reste **obligatoirement** conservé (verrouillé dans l'interface et dans le moteur).
- **Photos similaires** *(À vérifier)* : détection **100 % locale** d'images visuellement proches (empreinte perceptuelle *dHash*) avec curseur de sensibilité et **aperçu côte à côte** (miniature, résolution, taille, date). La meilleure qualité est conservée par défaut.
- **Gros fichiers & Fichiers oubliés** *(À vérifier)* : repère les fichiers dépassant une taille minimale (Mo) ou non modifiés depuis un certain nombre de jours.
- **Éléments vides** *(À vérifier)* : fichiers vides, dossiers vides et liens symboliques cassés.
- **Développement** *(À vérifier)* : détecte les dossiers régénérables (`node_modules`, `target`, `venv`, `.venv`, `__pycache__`) uniquement lorsqu'ils appartiennent à un projet reconnu.
- **Analyse du disque** *(Sûr)* : **graphique interactif** (fil d'Ariane cliquable, barre empilée colorée avec infobulles et barres proportionnelles cliquables pour explorer les sous-dossiers).
- **Rangement** *(Sûr)* :
  - règles personnalisées (extensions, mot-clé dans le nom, dossier cible, option par mois) testées avant les catégories par défaut,
  - **mode Simulation** affichant chaque déplacement prévu (`fichier → destination`) avant de toucher au disque,
  - **annulation persistante** (survit même au redémarrage) qui remet les fichiers en place sans écraser les conflits et supprime uniquement les dossiers vides créés.
- **Démarrage** *(Facile · Sûr)* : liste les programmes lancés au démarrage avec badge de risque et explication simple, permet de **désactiver ou réactiver en un clic** les entrées utilisateur (via `StartupApproved\Run` ou le dossier Démarrage, sans jamais supprimer de clé ni désinstaller), et offre un accès direct aux **Paramètres Windows** et au **Gestionnaire des tâches** pour les entrées système (`HKLM`).
- **Destructeur** *(Prudence)* : suppression définitive avec écrasement préalable, protégée par une **double confirmation** obligatoire (non garantie sur un SSD).
- **Paramètres & Historique** *(Sûr)* :
  - liste de **dossiers à ne jamais toucher**,
  - **rappel de nettoyage programmé** (tous les 7, 14 ou 30 jours, affiché sur le tableau de bord — **sans aucune suppression automatique**),
  - **historique complet des actions** et sauvegarde automatique des préférences en JSON local.
- **Export CSV** : exporte la liste des résultats au format CSV compatible Excel (UTF-8 avec BOM, séparateur `;`).

## Règles de sécurité intégrées

- **Aperçu et confirmation obligatoires** avant toute suppression ou déplacement.
- **Corbeille par défaut** (`trash`) pour toutes les suppressions standard.
- **Fichiers temporaires volumineux (≥ 4 Go)** : la corbeille Windows rejetant souvent les très gros fichiers (par ex. 30 Go), l'application propose une **suppression définitive rapide** avec **confirmation explicite obligatoire**, tout en gardant le passage par la corbeille pour les fichiers plus petits (y compris dans une sélection mixte, avec un bouton dédié *« Corbeille uniquement (petits fichiers) »*). Si l'envoi à la corbeille échoue malgré tout (corbeille pleine ou désactivée), aucune suppression automatique n'a lieu : une proposition explicite est affichée.
- **Double garde-fou** pour les actions irréversibles (*Destructeur* et *Vider la corbeille*).
- **Protection des dossiers système et personnels** : chemins relatifs, chemins avec `..`, préfixes Windows `\\?\`, casse Windows (`C:\Users\...`), dossiers système (`Windows`, `Program Files`, `Users`, etc.) et vos propres exclusions sont refusés.
- **Liens symboliques et jonctions NTFS non suivis**.
- **Fichiers verrouillés / accès refusé** : ignorés sans interrompre le travail, puis affichés clairement dans le **bilan** en bas de la fenêtre.
- **Aucune télémétrie ni accès réseau**.

## Organisation du code

```text
src/
├── main.rs            # Point d'entrée de l'application
├── models.rs          # Types partagés, catégories, risques et utilitaires
├── config.rs          # Sauvegarde JSON des préférences, historique et rappels
├── safety.rs          # Normalisation Windows, exclusions et verrou doublons
├── scanners.rs        # Analyses annulables avec progression et doublons en 3 étapes
├── similar_photos.rs  # Empreinte visuelle dHash locale et chargement de miniatures
├── startup.rs         # Liste, classification et activation/désactivation au démarrage
├── organize.rs        # Règles personnalisées, simulation, rangement et annulation
├── actions.rs         # Corbeille, destructeur, ouverture Explorateur et export CSV
└── ui/                # Interface graphique (thème, tableau de bord, graphique, vues)
```

## Compilation et lancement

### Prérequis

- [Rust et Cargo](https://www.rust-lang.org/tools/install) (toolchain stable, édition 2024)
- Sous Windows : [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (charge de travail « Développement Desktop en C++ »)

### Générer l'exécutable Windows

```bash
cargo build --release
```

L'exécutable prêt à l'emploi est généré ici :

```text
target/release/ultimate_rust_cleaner.exe
```

Vous pouvez aussi le lancer directement avec :

```bash
cargo run --release
```

## Tests et vérifications

Tous les tests automatisés s'exécutent exclusivement dans des dossiers temporaires isolés créés pour l'occasion puis supprimés automatiquement :

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Avertissements

- **Fermez vos navigateurs** (Chrome, Edge, Brave, Firefox) avant de nettoyer leurs caches afin d'éviter les fichiers verrouillés.
- **Vérifiez toujours l'aperçu** avant de confirmer une action, même avec la corbeille par défaut.
- **Destructeur et Vider la corbeille** sont des actions **irréversibles**. De plus, l'écrasement d'un fichier n'est pas garanti sur un SSD (en raison du *wear leveling*).
- Ce logiciel est fourni tel quel, sans garantie (voir [LICENSE](LICENSE)).

## Licence

Distribué sous licence MIT. Consultez [LICENSE](LICENSE) pour plus de détails.
