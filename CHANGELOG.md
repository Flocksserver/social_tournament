# Changelog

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
