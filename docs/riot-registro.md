# Registro en developer.riotgames.com

Esto se hace con tu cuenta de Riot: *Register Product → Personal API Key / Product*. Copia y pega:

**Product name:** Listo

**Product URL:** https://rickcbz.github.io/Listo/

**Source code:** https://github.com/RickCBz/Listo

**Downloads:** https://github.com/RickCBz/Listo/releases (Windows 10/11, 64-bit)

**Product description (EN):**
Listo is a free Windows tray app for League of Legends, with its source code public on GitHub. While the player is queued and away from the keyboard, it accepts the ready check, pre-selects (hovers) the bans and picks the player configured in advance for their role, and only locks them in when about 5 seconds remain in the turn. If the player is present and changes the selection, Listo locks the player's own choice. After the pick, it applies Riot's recommended rune page to a single page named "Listo" and never modifies other pages. Optionally (off by default), it posts a single message in the champion select chat with the player's role and their configured picks and bans. It uses only the League Client (LCU) API on 127.0.0.1, does not read or modify game memory, does not reveal player names, and does not interact with the game once the match starts. It is free, with an optional donation link, and is not available to players in Korea.

**LCU endpoints used:**
- WebSocket subscriptions: `OnJsonApiEvent_lol-gameflow_v1_gameflow-phase`, `OnJsonApiEvent_lol-matchmaking_v1_ready-check`, `OnJsonApiEvent_lol-champ-select_v1_session`
- `GET /lol-gameflow/v1/gameflow-phase`, `GET /lol-gameflow/v1/session`
- `POST /lol-matchmaking/v1/ready-check/accept`
- `GET /lol-champ-select/v1/session`, `GET /lol-champ-select/v1/pickable-champion-ids`, `GET /lol-champ-select/v1/bannable-champion-ids`
- `PATCH /lol-champ-select/v1/session/actions/{id}`
- `GET /lol-perks/v1/recommended-pages/champion/{championId}/position/{position}/map/{mapId}`
- `GET /lol-perks/v1/pages`, `POST /lol-perks/v1/pages`, `DELETE /lol-perks/v1/pages/{id}` (solo la página «Listo»)
- `GET /lol-chat/v1/conversations`, `POST /lol-chat/v1/conversations/{id}/messages` (opcional y apagado por defecto: un solo mensaje por selección con tu rol y tus opciones)
- `GET /lol-game-data/assets/v1/champion-summary.json` (nombres de campeones para ese mensaje)

**Static data:** Data Dragon (`ddragon.leagueoflegends.com`) para nombres e iconos de campeones.

**Monetización:** gratis, con un enlace opcional de donación (Ko-fi). Sin anuncios, sin funciones de pago.
