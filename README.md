# Pegalica RPC App

Application locale **Windows** (Tauri 2) qui expose un WebSocket (`ws://127.0.0.1:6464`) et transmet l'activité [Pegalica / RKL](https://app.rkl.yt) vers **Discord Rich Presence**.

Code source ouvert pour transparence : vous pouvez auditer, compiler et exécuter l'application vous-même.

## Fonctionnalités

- Pont WebSocket JSON v1 (`presence`, `update`, `clear`, `ping`)
- Discord Rich Presence via `discord-rich-presence`
- Icône dans la zone de notification avec statut Discord / clients connectés
- Démarrage automatique Windows activé par défaut au premier lancement (désactivable depuis le menu)
- Reconnexion Discord si le client desktop n'était pas ouvert au démarrage

## Prérequis

- Windows 10/11
- [Rust](https://rustup.rs/) (toolchain stable)
- Discord desktop ouvert sur la machine

## Variables d'environnement

| Variable | Défaut | Description |
|----------|--------|-------------|
| `DISCORD_APPLICATION_ID` | Client ID RKL | Application Discord pour la Rich Presence |
| `DISCORD_RPC_WS_PORT` | `6464` | Port WebSocket local |

## Compilation

```powershell
git clone https://github.com/Rykalout/pegalica-rpc-app.git
cd pegalica-rpc-app
.\build-rpc.bat
```

Binaire généré : `target\release\pegalica-rpc-app.exe`

Compilation manuelle :

```powershell
.\scripts\generate-icons.ps1
cargo build --release --manifest-path src-tauri/Cargo.toml
```

## Installateur Windows (optionnel)

```powershell
cargo install tauri-cli --locked
cargo tauri build --manifest-path src-tauri/Cargo.toml
```

Sortie : `src-tauri/target/release/bundle/nsis/`

## Utilisation

1. Lancer Discord
2. Lancer `pegalica-rpc-app.exe` (icône dans la zone de notification)
3. Activer **Discord RPC** dans Pegalica → Préférences → Intégrations
4. Lire un contenu sur Pegalica

Menu de l'icône :

- Statut Discord + nombre de clients WebSocket
- **Démarrer avec Windows** (toggle)
- Quitter

## Auto-start

Activé par défaut au **premier lancement** via `tauri-plugin-autostart`.

Paramètres : `%APPDATA%\PegalicaRpc\settings.json`

Script de secours (tâche planifiée) : `install-autostart.ps1`

## Protocole WebSocket

Messages entrants :

```json
{ "v": 1, "type": "presence", "payload": { ... } }
{ "v": 1, "type": "update", "payload": { ... } }
{ "v": 1, "type": "clear" }
{ "v": 1, "type": "ping" }
```

Réponses :

```json
{ "v": 1, "type": "ack" }
{ "v": 1, "type": "error", "message": "..." }
```

## Licence

MIT — voir [LICENSE](LICENSE).

## Sécurité

Voir [SECURITY.md](SECURITY.md).
