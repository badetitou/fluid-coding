---
id: 2
title: Supprimer une tâche depuis le board (archivage local, fermeture GitHub/GitLab)
status: in-progress
parent: null
branch: 2-supprimer-une-t-che-depuis-le-board-arch
remote: null
created: 2026-11-26T18:44:18Z
updated: 2026-11-26T18:48:11Z
labels: null
assignees: null
milestone: null
remote_key: null
symbols: null
cells: null
changes: null
pull_requests: null
---
## Context

Aujourd'hui, l'utilisateur ne peut pas supprimer une tâche depuis le board de fluid-coding. Il faut pouvoir le faire, avec deux comportements selon l'origine de la tâche :

- Tâche locale : elle est archivée. Elle reste récupérable et disparaît du board principal.
- Tâche liée à GitHub ou GitLab : elle est fermée côté forge.

Les tâches archivées restent consultables depuis le board (vue dédiée « Archivées »), mais pas dans la vue principale.

## Acceptance criteria

- [ ] Depuis le board, une action « Supprimer » est disponible sur une tâche.
- [ ] Avant toute suppression, une popup de confirmation demande validation. L'annulation ne change rien.
- [ ] Une tâche locale confirmée est marquée archivée et n'apparaît plus dans le board principal.
- [ ] Une tâche liée à GitHub ou GitLab confirmée est fermée côté forge, et le board reflète son nouvel état.
- [ ] Une vue « Archivées » depuis le board liste les tâches archivées.
- [ ] Une tâche archivée peut être restaurée (récupérable).
- [ ] Un échec côté forge est signalé à l'utilisateur et n'est pas silencieux ; la tâche locale n'est pas archivée dans ce cas.
- [ ] Les tests couvrent la logique d'archivage et la fermeture forge.

## Out of scope

- Suppression définitive (hard delete) d'une tâche.
- Suppression de tâches dans un état partagé ou sur d'autres dépôts que celui du projet courant.
- Modification de la logique de synchronisation des statuts hors fermeture.

## Sub-tasks
- [ ] Ajouter le statut « archivée » au modèle de tâche locale et au contrat (Rust + packages/contracts + fixtures)
- [ ] Exposer une route API pour archiver une tâche locale et restaurer une tâche archivée
- [ ] Exposer la fermeture d'une tâche GitHub/GitLab liée via le port de forge, avec erreurs typées
- [ ] Ajouter l'action Supprimer dans le board avec la popup de confirmation
- [ ] Ajouter la vue « Archivées » accessible depuis le board
- [ ] Tests : archivage local, fermeture forge, échec forge, annulation de la popup