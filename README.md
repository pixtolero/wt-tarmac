# wt-tarmac

Version Linux de **WT Skin Studio / TarmacWT**, écrite avec **GTK 4** et **libadwaita**.

> Based on [WT Skin Studio](https://github.com/Chirooon/wt-skin-studio) by [Chirooon](https://github.com/Chirooon).

## État du projet

Cette première version pose les bases du gestionnaire de skins :

- détection automatique de War Thunder dans Steam, y compris les bibliothèques Steam supplémentaires ;
- prise en charge des installations Steam natives et Flatpak ;
- validation du dossier de jeu avant toute modification ;
- liste des dossiers présents dans `UserSkins`, avec recherche ;
- création et ouverture du dossier `UserSkins`.

Le téléchargement de skins, l’importation et l’édition des cockpits seront ajoutés progressivement.

## Prérequis

- Rust avec Cargo ;
- GTK 4.10 ou plus récent ;
- libadwaita 1.5 ou plus récent ;
- `xdg-open` pour ouvrir un dossier depuis l’interface.

Sur Debian ou Ubuntu :

```bash
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
```

## Lancer l’application

```bash
cargo run -p wt-tarmac
```

L’application recherche d’abord une installation dans les dossiers Steam usuels. Si elle n’en trouve pas, utilisez **Choisir le dossier du jeu** et sélectionnez le dossier `War Thunder`.

## Tests

Le noyau ne dépend pas de GTK et peut être testé séparément :

```bash
cargo test -p wt-tarmac-core
```

Pour vérifier toute l’interface sur une machine avec les bibliothèques GTK installées :

```bash
cargo check --workspace
```

## Structure

- `crates/core` : détection Steam, validation des installations et lecture de `UserSkins` ;
- `crates/app` : interface GTK/libadwaita.

WT Tarmac est un projet indépendant, sans affiliation avec Gaijin.
