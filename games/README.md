# Telly Games

Two-player games on the TV, with phones as controllers. No app: scan the code on the TV and tap Join.

- **Pong.** Slide your thumb to move your paddle. First to 7.
- **Trivia Buzzer.** Both phones become a buzzer. The first to buzz answers; if they miss, the other one can steal.
  Ten questions, in English and Indonesian.

It is a small Kodi add-on, `script.telly.games`. Nothing runs until you open it, only the chosen game is loaded, and
Back closes it.

## Install

You need Python 3 and `qrencode` on your computer.

```sh
games/install.sh root@<box-ip>
```

With the [Telly skin](../skin/README.md), **Games** appears in the home menu. Otherwise it's under
**Add-ons > Program add-ons**. The code on the TV holds the box's address, so install again if that changes.

## How it works

| File | What it does |
|---|---|
| `main.py` | The TV screen and the menu, 30 times a second |
| `room.py` | Two seats, and a web server on port 8766 that only runs while the games are open |
| `phone.html` | The controller page |
| `pong.py`, `trivia.py` | The rules. They know nothing about Kodi, so they are easy to test |
| `questions.json` | Starter questions, for when Telly has none ready |

Trivia questions come from [the server](../server/README.md): it asks the AI relay for more ahead of time and keeps them in
`/storage/telly/trivia.json`. Only a topic is sent, and the relay key never reaches the add-on or the phones. An AI
writes them, so now and then one will be wrong.

Pong shows each phone's delay in the corner. Under about 50 ms feels direct; if it's much higher, move the box or
the phone closer to the router.

Like Telly's page, this works for anyone on your Wi-Fi and refuses everyone else.

## Add a game

Write a class with `hear(seat, message)`, `phone(seat)`, `tick(dt)` and `score`, then give it a button in `games.xml`
and a line in `onClick` and `frame` in `main.py`.

```sh
python3 -m unittest games/test_games.py
```
