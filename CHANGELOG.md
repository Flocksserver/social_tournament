# Changelog

## 0.11.1

### Changed

- Single match for `4m + 2` players: the two extra players are inserted into the perfect
  schedule of `4m` players, the two players they replace play the single match. 74, 82, 86 and
  98 players get one or two rounds more without any repeated encounter (98 players: 31 instead
  of 29 rounds).
- The insertions of extra players are searched offline with a much larger budget and stored in
  the library: 78 players with byes for two players reach the maximum of 25 rounds (96 of 148
  combinations), 58, 82 and 98 players with byes for two players one round more. The search no
  longer runs when a tournament is drawn, which saves up to a second in the cases where it
  failed.
- 22 players with a single match: 6 instead of 5 rounds without any repeated encounter, a
  schedule found with the SAT solver kissat. For the other small cases (17 to 26 players below
  the maximum) it found nothing within 30 minutes each.

## 0.11.0

### Added

- More double tournaments without any repeated encounter: 95 instead of 67 of the 148
  combinations of 16 to 100 players and special groups reach the maximum of
  `(players - 1) / 3` rounds.
  - With a 3-player double or byes for three players, the precomputed perfect schedule of one
    player more is used, the extra player becomes the dummy (47, 59, 71, 83 and 95 players).
  - With one or two players more than a perfect schedule of `4m` players, the extra players are
    inserted into its rounds: they take the place of players who have a bye, or one group is
    split into a single match and a 3-player double with the extra player (41, 45, 53, 54, 57,
    65, 66, 69, 77, 81 and 89 players). Several other cases get one or two rounds more without
    repetition (for example 73, 85, 93 and 97 players).

### Changed

- The sub-rounds are first evened out by the difference between the players with the fewest
  and the most matches in the last sub-round (what the statistics show), then by the sum of
  squares. 16 players, 5 rounds, 3 tables, evenly: 1 to 4 matches instead of 0 to 4, the best
  these groups allow; 24 players, 7 rounds, 4 tables, evenly: 2 to 4 instead of 2 to 5.

## 0.10.1

### Changed

- The sub-rounds are now evened out over the whole tournament, not round by round. In rotational
  schedules all matches of a round often have waited the same so far, then the order of the
  matches decided and a fixed player always played first. A simulated annealing over all rounds
  now spreads the late matches (24 players, 7 rounds, 4 tables: between 2 and 3 matches in the
  last sub-round per player instead of 1 to 4; 100 players, 33 rounds, 15 tables: 13 to 14
  instead of 12 to 15). The result stays deterministic.

## 0.10.0

### New

- Known schedules for 44, 56, 68 and 80 players reach the most rounds possible (14, 18, 22 and 26,
  everybody meets everybody but one), and 92 players get 29 rounds (0.9: 13, 17, 20, 24 and 27).
  The same holds with one player less. They are resolvable designs from the BoRAT database of
  Miller, Valkov and Abel. Perfect schedules now reach `(players - 1) / 3` rounds for 67 of the
  148 combinations of 16 to 100 players and special groups (0.9: 54).
- `SocialTournament::set_player_names()`: names printed on the route cards and referee sheets
  instead of the playing cards. Long names are shrunk or shortened, characters the PDF fonts do
  not know are replaced (for example "Ł" by "L").
- `Statistics::matches_in_last_sub_round`: the fewest and most matches of a player in the last
  sub-round of a round, once the tables are distributed.

### Changed

- With fewer tables than matches, the players who have played in late sub-rounds most often play
  first. Before, the sub-round only depended on the position of the match, so in rotational
  schedules the same players played last in almost every round (44 players on 7 tables: between
  0 and 11 of 14 rounds, now between 4 and 6).
- Byes no longer take a table, which could cause an unnecessary sub-round.
- `Statistics` has a new field.

## 0.9.1

### New

- `SocialTournament::statistics()`: quality of a drawn tournament, i.e. repeated encounters
  (with the unavoidable lower bound), repeated partners, how the repetitions are spread over the
  players and the byes per player.
- `SocialTournament::matches()`: the matches as they are played (round, sub-round, table and
  players), without placeholder players, and `SocialTournament::byes()`: the players without a
  match in every round. `SocialTournament::player_name()` gives the playing card name of a
  player. Useful to show the schedule before creating PDFs.

## 0.9.0

### New

- Precomputed base rounds for the rotational construction for 16 to 100 players and every
  `DrawOption`, found by an offline search with hours of computing time. Schedules without any
  repeated encounter now reach the theoretical maximum of `(players - 1) / 3` rounds for 54 of the
  148 combinations, for example 64 players with 21 rounds, 72 with 23, 76 with 25, 84 with 27,
  88 with 29, 96 with 31 and 100 with 33, and 34, 37, 38, 41, 43, 45 and 47 players (0.8.1:
  between 117 and 299 repeated encounters for 64 to 100 players). These schedules are drawn in
  milliseconds instead of up to nine seconds, independent of the random seed.
- Unavoidable repeated encounters are spread more evenly over the players: after the search,
  a balancing step moves players with more repeated encounters than the average, without
  increasing the number of repeated encounters or partners.

### Changed

- Different schedules for many player counts, for example the 24-player example in the README.

## 0.8.1

- 32 players get a schedule without any repeated encounter for up to 10 rounds (0.8.0: 9),
  and so do 31 players with every `DrawOption`. It is the known solution of the original
  social golfer problem by Aguado (2004). Drawing 32 players with 10 rounds now takes
  milliseconds instead of about three seconds.

## 0.8.0

### New

- Rotational construction for double tournaments: one base round is searched, the other rounds
  are shifted copies of it. Schedules without any repeated encounter now reach the theoretical
  maximum of `(players - 1) / 3` rounds for many player counts, for example 24 players with
  7 rounds, 28 with 9, 36 with 11, 40 with 13, 48 with 15 and 52 with 17 (0.7: 6, 6, 8, 10,
  11 and 13 rounds). 39 players with a 3-player double get 12 perfect rounds.
- With more rounds than a perfect schedule allows, partners never repeat (whist tournaments),
  for example 16 or 20 players with 12 rounds.
- When both methods give a schedule, the one with fewer repeated partners wins, then the one
  with fewer repeated encounters.

### Changes

- Drawing a double tournament can take up to about three seconds close to the maximum number
  of rounds.

## 0.7.0

### New

- Route cards for single tournaments: `create_route_cards_pdf` now works for
  `TournamentConfig::Single` too.
- Referee sheets for single and double tournaments: `create_referee_sheets_pdf` creates one
  sheet per match with the round, the table, the players and fields for five sets, six
  sheets on an A4 page.

### Breaking changes

- `Error::RouteCardsNotSupported` was removed, route cards are available for all tournaments.
- Single tournaments with an odd number of players: the match against the placeholder player
  (id `number_of_players`) is no longer part of the round. The player without a match has a
  bye. Before, that match also took a table in `distribute`.

### Fixes

- Route cards show the sub-round ("Round 3-2") whenever a round needs more tables than
  available. Before, this depended on an estimate that missed some cases, for example
  38 players on 9 tables, so two matches showed the same round and table.
- `DistributionOption::Evenly` used one sub-round too many when the number of matches is a
  multiple of the tables, for example 3 + 3 + 2 instead of 4 + 4 for 8 matches on 4 tables.
- The examples for the single draw and the table distribution in the documentation show the
  real output.

## 0.6.0

### Breaking changes

- `Error::DefaultError()` was removed. The methods of `SocialTournament` now return
  descriptive errors:
  - `Error::NotDrawn`: `distribute` or `create_route_cards_pdf` was called before `draw`.
  - `Error::NotDistributed`: `create_route_cards_pdf` was called before `distribute`.
  - `Error::NoTables`: `TableConfig::available_tables` is 0. Before, `distribute` panicked.
  - `Error::RouteCardsNotSupported`: route cards for single tournaments. Before,
    `create_route_cards_pdf` returned `Ok(())` without a PDF.

  Code that matched on `Error::DefaultError()` has to match on these variants instead.
  Code that only uses `?` or `unwrap()` does not need any change.
- `Result` is now public: `social_tournament::Result<T>`.
- The double tournament is drawn differently, so the same configuration gives other
  matches than in 0.5.
- Minimum supported Rust version is 1.88.

### Improvements

- The double tournament is drawn with a local search for the social golfer problem
  (simulated annealing, then an exact search that rebuilds three rounds at a time).
  Players meet each other as rarely as possible, partners and opponents no longer repeat
  in typical setups and byes, single matches and doubles with 3 players are spread evenly.
  The result is deterministic.
- Route cards in the PDF are ordered by player. Before, the order was random.
- The PDF is about 12% smaller, the playing cards are embedded as JPEG files.
- The library does not print to stdout any more.

### Dependencies

- printpdf 0.4 -> 0.6, thiserror 1 -> 2
- removed base64 and lazy_static
- edition 2021
