# UltimateRustCleaner

Application **Windows** (`eframe` / `egui`) et **Android** (Kotlin / Jetpack Compose + cœur Rust partagé `cleaner-core` via `UniFFI`) pour analyser, nettoyer et ranger vos fichiers en toute sécurité. **100 % locale et hors ligne** : aucun envoi de données sur Internet, aucune permission `INTERNET` sur Android et aucun « booster de RAM ».

## Téléchargement (Windows & Android)

Rendez-vous sur la page des **[Releases GitHub](https://github.com/saucefourmi/ultimate-rust-cleaner/releases/latest)** (ou l'onglet **Actions → Build Android APK** pour les builds en cours) et téléchargez le fichier correspondant à votre appareil :

- **`UltimateRustCleaner-Setup.exe`** *(Windows — Recommandé)* : installeur Windows guidé en français (Menu Démarrer, Bureau, désinstallation propre).
- **`UltimateRustCleaner-Windows.zip`** *(Windows — Portable)* : archive sans installation — décompressez puis lancez `UltimateRustCleaner.exe`.
- **`UltimateRustCleaner-Android.apk`** *(Android 8.0+)* : application native Kotlin/Compose partageant le même moteur Rust (`blake3`, `dHash`, rangement/undo, garde-fous). Activez l'installation depuis sources inconnues si demandé, puis accordez l'autorisation *Accès à tous les fichiers* au premier lancement.

> **Note Windows SmartScreen** : comme l'application n'est pas signée numériquement, Windows peut afficher un avertissement *« Windows a protégé votre ordinateur »*. Cliquez sur **Informations complémentaires** puis **Exécuter quand même**.

## Version Android (spécificités)

- **100 % hors ligne** : le manifeste Android ne déclare aucune permission `INTERNET`.
- **Interface mobile native** : navigation tactile à 5 onglets (*Accueil*, *Nettoyer*, *Médias*, *Disque*, *Réglages*), thème *Claude Code Dark* / *Parchemin* / *Système*, confirmations en feuilles modales et service de premier plan pour les analyses longues.
- **Corbeille locale intégrée** : les éléments supprimés sont isolés dans `.UltimateCleanerTrash` (masqué de la galerie via `.nomedia`), restaurables en un clic ou vidables définitivement avec double confirmation.
- **Nettoyage adapté Android** : repère les téléchargements incomplets, journaux, caches `.thumbnails`, fichiers temporaires et installateurs `.apk` oubliés dans `Download`, tout en protégeant automatiquement `/system`, `Android/data`, `Android/obb` et vos exclusions.
- **Build APK automatique** : le workflow [android-apk.yml](.github/workflows/android-apk.yml) compile les bibliothèques natives Rust (`arm64-v8a` + `armeabi-v7a` via `cargo-ndk`), génère les bindings Kotlin UniFFI et produit `UltimateRustCleaner-Android.apk` (en artifact sur chaque push `main` ou via *Run workflow*, et attaché aux Releases sur tag `v*`).

## Fonctionnalités

- **Tableau de bord** : guide débutant avec légende des niveaux de risque, espace disque disponible de chaque lecteur, espace récupérable estimé, dernière action enregistrée et bouton **Analyser maintenant**.
- **Interface soignée (Clair / Sombre — thème Claude Code Dark)** : barre de titre personnalisée intégrée avec icône sans bordure, menu latéral regroupé par risque, police monospace `Cascadia Mono`, barres de défilement fines, badge et filtres de niveau de risque par fichier (**Facile · Sûr**, **Moyen · À vérifier**, **Dangereux**), bouton **Cocher uniquement les faciles**, recherche instantanée, tri (*Taille, Risque, Nom, Information, Date*), total de sélection affiché en permanence et bouton **Emplacement** (ouvre l'Explorateur Windows directement sur le fichier).
- **Analyses rapides en arrière-plan** : la fenêtre reste fluide pendant l'analyse, avec barre de progression, compteur d'éléments parcourus et bouton **Annuler**.
- **Nettoyage** *(Facile · Sûr)* : détecte les fichiers temporaires de plus de 24 h (en vérifiant l'activité récente des sous-dossiers) et les caches courants des navigateurs et outils de développement. Option pour vider la corbeille avec double confirmation.
- **Doublons** *(Moyen · À vérifier)* : recherche rapide en **3 étapes** (taille, empreinte partielle, puis empreinte complète `blake3`). Au moins un exemplaire par groupe reste **obligatoirement** conservé.
- **Photos similaires** *(Moyen · À vérifier)* : détection **100 % locale** d'images visuellement proches avec curseur de sensibilité et **aperçu côte à côte** (miniature, résolution, taille, date). La meilleure qualité est conservée par défaut.
- **Gros fichiers & Fichiers oubliés** *(Moyen · À vérifier)* : repère les fichiers dépassant une taille minimale (Mo) ou non modifiés depuis un certain nombre de jours.
- **Éléments vides** *(Moyen · À vérifier)* : fichiers vides, dossiers vides et liens symboliques cassés.
- **Développement** *(Moyen · À vérifier)* : détecte les dossiers régénérables (`node_modules`, `target`, `venv`, `.venv`, `__pycache__`) liés à un projet reconnu.
- **Analyse du disque** *(Facile · Sûr)* : **graphique interactif** (fil d'Ariane cliquable, barre empilée colorée avec infobulles et barres proportionnelles cliquables pour explorer les sous-dossiers).
- **Rangement** *(Facile · Sûr)* : règles personnalisées (extensions, mot-clé dans le nom, dossier cible, option par mois), **mode Simulation** avant déplacement et **annulation persistante** (même après redémarrage).
- **Démarrage** *(Facile · Sûr)* : liste les programmes lancés au démarrage avec badge de risque et explication simple, permet de **désactiver ou réactiver en un clic** les entrées utilisateur (de façon réversible, sans désinstaller) et offre un accès direct aux **Paramètres Windows** et au **Gestionnaire des tâches** pour les entrées système (`HKLM`).
- **Destructeur** *(Dangereux)* : suppression définitive avec écrasement préalable, protégée par une **double confirmation** obligatoire (non garantie sur un SSD).
- **Paramètres & Historique** *(Réglages)* : choix du thème, liste de **dossiers à ne jamais toucher**, **rappel de nettoyage programmé** (sans aucune suppression automatique), **historique complet des actions** et sauvegarde automatique des préférences en JSON local.
- **Export CSV** : exporte la liste des résultats au format CSV compatible Excel (UTF-8 avec BOM, séparateur `;`).

## Règles de sécurité intégrées

- **Aperçu et confirmation obligatoires** avant toute suppression ou déplacement.
- **Corbeille par défaut** pour toutes les suppressions standard.
- **Fichiers temporaires volumineux (≥ 4 Go)** : la corbeille Windows rejetant souvent les très gros fichiers (par ex. 30 Go), l'application propose une **suppression définitive rapide** avec **confirmation explicite obligatoire**, tout en gardant le passage par la corbeille pour les fichiers plus petits. Si l'envoi à la corbeille échoue malgré tout, aucune suppression automatique n'a lieu.
- **Double garde-fou** pour les actions irréversibles (*Destructeur* et *Vider la corbeille*).
- **Protection des dossiers système et personnels** : dossiers système (`Windows`, `Program Files`, `Users`, etc.) et vos propres exclusions sont refusés.
- **Liens symboliques et jonctions NTFS non suivis**.
- **Fichiers verrouillés / accès refusé** : ignorés sans interrompre le travail, puis affichés clairement dans le **bilan** en bas de la fenêtre.
- **Aucune télémétrie ni accès réseau**.

## Avertissements

- **Fermez vos navigateurs** (Chrome, Edge, Brave, Firefox) avant de nettoyer leurs caches afin d'éviter les fichiers verrouillés.
- **Vérifiez toujours l'aperçu** avant de confirmer une action, même avec la corbeille par défaut.
- **Destructeur et Vider la corbeille** sont des actions **irréversibles**. De plus, l'écrasement d'un fichier n'est pas garanti sur un SSD (en raison du *wear leveling*).
- Ce logiciel est fourni tel quel, sans garantie (voir [LICENSE](LICENSE)).

## Licence

Distribué sous licence MIT. Consultez [LICENSE](LICENSE) pour plus de détails.
