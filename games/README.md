# Telly Games

Games for two on the TV, and one you can play alone, with phones as controllers. No app: scan the code on the TV and tap Join.

- **Pong.** Slide your thumb to move your paddle. First to 7.
- **Trivia Buzzer.** Both phones become a buzzer. The first to buzz answers; if they miss, the other one can steal.
  Ten questions, in English and Indonesian.
- **Emoji Guess.** The same, but the clue is a row of emoji on your phone.
- **Quick Draw.** Wait for GO!, then the first tap wins. Too early and the other one gets the point.
- **Tug of War.** Tap like mad to pull the knot to your side. Best of three.
- **Light Trails.** Two riders leave a trail behind them. Hit anything and you're out. First to 5.
- **Connect Four.** You know this one. The loser starts the next game.
- **Tumble.** Turn and drop the falling pieces to fill whole rows. Alone, clear as many as you can; with two, the last
  one standing wins, and clearing several rows at once pushes rows up on the other side.

Every bounce, point and win has its own little sound on the TV. Too loud? Use the TV's volume, or the mute button on Telly's page.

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
| `pong.py`, `trivia.py` and so on | One game each. They know nothing about Kodi, so they are easy to test |
| `resources/sounds/` | The sound effects, made by `games/sounds.py` out of plain sine waves |
| `trivia.json`, `emoji.json` | Starter questions, for when Telly has none ready |

Questions and emoji puzzles come from [the server](../server/README.md): it asks the AI relay for more ahead of time and keeps them in
`/storage/telly/trivia.json` and `trivia.json.emoji`. Only a topic is sent, and the relay key never reaches the add-on or the phones. An AI
writes them, so now and then one will be wrong.

Pong shows each phone's delay in the corner. Under about 50 ms feels direct; if it's much higher, move the box or
the phone closer to the router.

Like Telly's page, this works for anyone on your Wi-Fi and refuses everyone else.

## Add a game

1. Write a class with `score`, `sounds` (a list of the ones to play next), `winner`, `hear(seat, message)`, `phone(seat)`, `tick(dt)` and `draw(screen)`.
   `quickdraw.py` is a short example.
2. Add it to `GAMES` in `main.py`, and a button with that number to `games.xml`.
   Only games with a `ready(here)` can start with one phone; see `tumble.py`.
3. Add its TV screen to `games.xml`, shown when the property `game` is the class name in lower case.

```sh
python3 -m unittest games/test_games.py
```
