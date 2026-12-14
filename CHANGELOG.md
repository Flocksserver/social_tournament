# Changelog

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
