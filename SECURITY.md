# Sécurité

## Ce que fait l'application

`pegalica-rpc-app` est un pont **local uniquement** entre le navigateur (Pegalica / RKL) et le client Discord desktop. Elle :

- écoute sur `127.0.0.1` (localhost), pas sur le réseau ;
- ne collecte ni n'envoie de données vers un serveur tiers (hors Discord via IPC local) ;
- ne stocke pas de mots de passe ni de tokens Emby.

## Modèle de confiance

Le WebSocket local (`ws://127.0.0.1:6464` par défaut) **n'est pas authentifié** : tout programme sur la machine de l'utilisateur peut modifier la Rich Presence Discord affichée. L'impact se limite au profil Discord local (texte, images, boutons de la présence), pas à l'infrastructure Pegalica.

Sur un site distant (ex. `app.rkl.yt`), le navigateur peut se connecter au pont local si l'utilisateur autorise l'accès au réseau local (Chrome Private Network Access).

## Secrets

Le **Discord Application ID** présent dans le code est public par conception (Rich Presence). Il ne permet pas de contrôler un bot Discord ni d'accéder à un serveur sans le token bot / client secret (non inclus dans ce dépôt).

## Signaler un problème

Ouvrez une issue sur GitHub en décrivant le scénario, la version de l'app et l'impact estimé.
