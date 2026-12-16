[![crates.io](https://img.shields.io/crates/v/social_tournament.svg)](https://crates.io/crates/social_tournament)
[![Documentation](https://docs.rs/social_tournament/badge.svg)](https://docs.rs/social_tournament)
[![Workflow](https://github.com/flocksserver/social_tournament/workflows/Rust/badge.svg)](https://github.com/flocksserver/social_tournament/workflows/Rust/badge.svg)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](https://opensource.org/licenses/Apache-2.0)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)


# Social Tournament

This is a library for creating tournament schedules for the sport I love.

🏓  table tennis 🏓

The focus is on meeting as many opponents and teammates as possible during the tournament. One can draw a single or double tournament.

## Example

### Single
Get rounds for a single tournament (round robin)
```rust
use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};

let mut tournament = SocialTournament::new(TournamentConfig::Single {
    number_of_players: 12,
    number_of_rounds: 2,
    table_config: TableConfig { available_tables: 10, distribution_option: None }
});

tournament.draw().unwrap();
let rounds: Vec<Round> = tournament.rounds.unwrap();
/*
Creates:
Round number: 0
SingleMatch { a: 0, b: 11 }
SingleMatch { a: 1, b: 10 }
SingleMatch { a: 2, b: 9 }
SingleMatch { a: 3, b: 8 }
SingleMatch { a: 4, b: 7 }
SingleMatch { a: 5, b: 6 }
--------------
Round number: 1
SingleMatch { a: 1, b: 11 }
SingleMatch { a: 2, b: 0 }
SingleMatch { a: 3, b: 10 }
SingleMatch { a: 4, b: 9 }
SingleMatch { a: 5, b: 8 }
SingleMatch { a: 6, b: 7 }
--------------
...
*/
```

For an odd number of players one player has a bye in each round. That player is not part of
the round's matches, the byes are spread evenly over all players.

### Double
If you want to get rounds for a double tournament you have to do the following:
```rust
use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};

let mut tournament = SocialTournament::new(TournamentConfig::Double {
    number_of_players: 24,
    number_of_rounds: 2,
    draw_option: None,
    table_config: TableConfig { available_tables: 10, distribution_option: None }
});

tournament.draw().unwrap();
let rounds: Vec<Round> = tournament.rounds.unwrap();
/*
Creates:
Round number: 0
DoubleMatch { double_a: (22, 17), double_b: (6, 11) }
DoubleMatch { double_a: (23, 3), double_b: (13, 18) }
DoubleMatch { double_a: (21, 10), double_b: (20, 4) }
DoubleMatch { double_a: (2, 19), double_b: (15, 14) }
DoubleMatch { double_a: (9, 5), double_b: (1, 0) }
DoubleMatch { double_a: (16, 12), double_b: (8, 7) }
--------------
Round number: 1
DoubleMatch { double_a: (22, 18), double_b: (0, 12) }
DoubleMatch { double_a: (23, 4), double_b: (7, 19) }
DoubleMatch { double_a: (21, 11), double_b: (14, 5) }
DoubleMatch { double_a: (3, 20), double_b: (16, 15) }
DoubleMatch { double_a: (10, 6), double_b: (2, 1) }
DoubleMatch { double_a: (17, 13), double_b: (9, 8) }
--------------
...
*/
```

#### How the double tournament is drawn
Drawing a double tournament is a variant of the [social golfer problem](https://www.csplib.org/Problems/prob010/):
every round the players are split into groups of four and nobody should meet anybody twice.
The library combines two methods and keeps the better result:

1. **Rotational construction.** The players are arranged as `3 x q` points plus a few fixed points
   (dummy players for 3-player doubles, single matches or byes are always fixed points). Only one
   base round is searched, every other round is the base round shifted by one, two, ... positions.
   Whether two players meet twice then only depends on their difference, so the search checks
   differences instead of whole rounds. This is the difference method of design theory, extended in
   two ways: only the requested rounds count (so a difference may be reused when the shifts are far
   enough apart), and partners, all encounters and special roles have separate limits. A symmetric
   variant rotates the three levels as well, which finds the hard cases within milliseconds.
   For 16 to 100 players the base rounds with the most perfect rounds that an offline search found
   (hours of computing time, more structures) are part of the library, so these schedules are
   available instantly.
2. **Local search.** Simulated annealing on the whole schedule (swapping two players of the same
   round), then rounds are rebuilt with an exact backtracking search, then the partners inside each
   group are chosen.

With the constructions, schedules without any repetition reach the theoretical maximum of
`(players - 1) / 3` rounds for 96 of the 148 combinations of 16 to 100 players and special groups,
for example for 24, 28, 36, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84, 88, 96 and 100 players
(24 players: 7 rounds, 40: 13, 100: 33), and stay at most a few rounds below it otherwise. Local
search alone and the published metaheuristics for the social golfer problem stop several rounds
earlier (28 players: 7 rounds, 40 players: 10).
Some schedules are known from design theory but not found by the construction. The library
contains them, they are used for their number of players and one player less (the missing player
becomes the dummy):

* 32 players, 10 rounds: the solution of the original social golfer problem by Aguado (2004),
* 44, 56, 68 and 80 players with 14, 18, 22 and 26 rounds (everybody meets everybody but one) and
  92 players with 29 rounds, from the [BoRAT](https://alicemiller2.github.io/borat_git_pages/)
  database of Miller, Valkov and Abel (2025).

The precomputed schedules are used the same way with one player less. With one or two players
more than a perfect schedule of `4m` players, the extra players are inserted into its rounds:
each takes the place of a player who has a bye, or one group is split into a single match and a
3-player double with the extra player. With a single match for `4m + 2` players, the two extra
players take the places of two players who never meet in the schedule of `4m` players, and those
two play the single match (this needs a schedule with fewer than its maximum rounds). A small
local search chooses the groups so that the extra players meet nobody twice and byes and single
matches go to different players, else to at most two each. It needs up to minutes, so it ran
offline and its choices are part of the library as well. For 22 players with a single match the
library contains a schedule with 6 rounds found by the SAT solver kissat.
With more rounds than that, the construction builds whist tournaments: partners never repeat.

As a result

* players meet each other (as partner or opponent) as rarely as possible,
* if repeated encounters can not be avoided, they are spread evenly over the players: nobody gets
  many more of them than the others,
* partners repeat as rarely as possible, before all other encounters,
* byes, single matches and doubles with only 3 players are spread evenly over all players,
* the result is deterministic, the same input always gives the same schedule.

Schedules from the precomputed base rounds take milliseconds. Otherwise, close to the maximum
number of rounds, drawing can take up to about three seconds.

#### Double Options
For a number of players that is not divisible by 4 you can choose between three `DrawOption`.
Each round looks like this:

| Players short of a multiple of 4 | `AllInAction` (default) | `ForceDoubleOnly` | `ValidCompositionsOnly` |
|---|---|---|---|
| 1 (e.g. 23 players) | one double with 3 players | 3 byes | 3 byes |
| 2 (e.g. 22 players) | one single match | 2 byes | one single match |
| 3 (e.g. 21 players) | one single match and one double with 3 players | 1 bye | 1 bye |

Players with a bye are not part of the round's matches. The other cases are filled up with
placeholders, player ids >= `number_of_players`:

* single match: `DoubleMatch { double_a: (a, b), double_b: (placeholder, placeholder) }`, `a` plays against `b`
* double with 3 players: one of the four ids is a placeholder

The PDFs handle this already. If you use the schedule yourself, you have to handle it too.

### Table distribution
Tournament matches take place on tables in a room or gym. If the tournament is drawn, you can distribute the
matches in each round to available tables. Specify how many tables you can provide for the tournament in your room or gym. 
The algorithm ensures that enough sub-rounds are formed. You can specify the forming method by providing the DistributionOption. 
Depending on the option you choose, can have as many matches as possible in a sub-round or mainly even matches in each sub-round.
The players who have played in late sub-rounds most often so far play first, so everybody waits about equally often.
Byes do not take a table.
```rust
use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};
use social_tournament::table::Table;

let mut tournament = SocialTournament::new(TournamentConfig::Double {
    number_of_players: 24,
    number_of_rounds: 2,
    draw_option: None,
    table_config: TableConfig { available_tables: 4, distribution_option: None }
});

tournament.draw().unwrap();
tournament.distribute().unwrap();

let tables: Vec<Vec<Table>> = tournament.tables.unwrap();
/*
Creates:
Table { table_number: 0, occupied_number: 0 }
Table { table_number: 1, occupied_number: 0 }
Table { table_number: 2, occupied_number: 0 }
Table { table_number: 3, occupied_number: 0 }
Table { table_number: 0, occupied_number: 1 }
Table { table_number: 1, occupied_number: 1 }
--------------
Table { table_number: 0, occupied_number: 0 }
Table { table_number: 1, occupied_number: 0 }
Table { table_number: 2, occupied_number: 0 }
Table { table_number: 3, occupied_number: 0 }
Table { table_number: 0, occupied_number: 1 }
Table { table_number: 1, occupied_number: 1 }
--------------
*/
```
### PDF creation
For single and double tournaments you can create two kinds of PDFs:

- **Route cards** with `create_route_cards_pdf`: one card per player with a playing card as identity and a field for
  each round with the table, the opponents and, in a double, the partner.
- **Referee sheets** with `create_referee_sheets_pdf`: one sheet per match with the round, the table, the players and
  fields for five sets. Six sheets fit on one A4 page.

Available languages are English and German.
```rust
use social_tournament::{Round, SocialTournament, TournamentConfig, TableConfig};
use social_tournament::table::Table;
use social_tournament::pdf::language::Language;

let mut tournament = SocialTournament::new(TournamentConfig::Double {
    number_of_players: 24,
    number_of_rounds: 2,
    draw_option: None,
    table_config: TableConfig { available_tables: 10, distribution_option: None }
});

tournament.draw().unwrap();
tournament.distribute().unwrap();
tournament.create_route_cards_pdf(Language::EN).unwrap();
// or: tournament.create_referee_sheets_pdf(Language::EN).unwrap();

let pdf: Vec<u8> = tournament.pdf.unwrap();
```
Samples (20 players, 12 rounds, 10 tables, German): [route cards](https://github.com/Flocksserver/social_tournament/blob/master/sample.pdf),
[referee sheets](https://github.com/Flocksserver/social_tournament/blob/master/sample_referee_sheets.pdf).

### Player names
The playing cards are the draw: shuffle them and deal them to the players. If you know the players
in advance, you can print their names instead. Shuffle the list of names first, otherwise its order
(by club, by strength, alphabetically) decides who plays with whom:
```rust
use social_tournament::{SocialTournament, TournamentConfig, TableConfig};
use social_tournament::pdf::language::Language;

let mut tournament = SocialTournament::new(TournamentConfig::Single {
    number_of_players: 4,
    number_of_rounds: 3,
    table_config: TableConfig { available_tables: 2, distribution_option: None }
});
// already shuffled, players without a name keep their playing card
tournament.set_player_names(["Lena", "Jonas", "Mia", "Paul"]);
tournament.draw().unwrap();
tournament.distribute().unwrap();
tournament.create_referee_sheets_pdf(Language::EN).unwrap();
```
The referee sheets and the route cards show the names, the route card of a player still shows the
playing card and prints the name below it.

### Schedule and quality
To show the schedule before creating PDFs, `matches()` gives the matches as they are played (round, sub-round,
table and players, without placeholders), `byes()` the players without a match in every round and `player_name()`
the name of a player. `statistics()` tells how good the draw is, including how often a player plays in the
last sub-round:
```rust
use social_tournament::{SocialTournament, TournamentConfig, TableConfig};

let mut tournament = SocialTournament::new(TournamentConfig::Double {
    number_of_players: 40,
    number_of_rounds: 14,
    draw_option: None,
    table_config: TableConfig { available_tables: 10, distribution_option: None }
});
tournament.draw().unwrap();
let statistics = tournament.statistics().unwrap();
// every player meets 42 times but there are only 39 others: repetitions can not be avoided
assert!(statistics.unavoidable_repeated_encounters > 0);
assert!(statistics.repeated_encounters >= statistics.unavoidable_repeated_encounters);
assert_eq!(statistics.repeated_partners, 0);
```

## Runnable example
[examples/pdf.rs](examples/pdf.rs) draws a tournament and writes both PDFs, it creates the samples above:
```sh
cargo run --release --example pdf -- out_dir
```

## License

Licensed under either of

* Apache License, Version 2.0, ([LICENSE-APACHE](https://github.com/Flocksserver/social_tournament/blob/master/LICENSE_APACHE) or https://www.apache.org/licenses/LICENSE-2.0)
* MIT license ([LICENSE-MIT](https://github.com/Flocksserver/social_tournament/blob/master/LICENSE_MIT) or https://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.