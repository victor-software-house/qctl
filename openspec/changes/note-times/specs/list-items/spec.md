# Spec Delta

## MODIFIED Requirements

### Requirement: The instructions say how to date a note

`qctl instructions` SHALL say that `add` and `edit` open each note with the minute it is added, followed by a comma, not a colon, because a colon followed by a space, or a space followed by `#`, inside a line forces YAML quoting.
It SHALL say not to type the date, and never to rewrite existing note text to achieve it.

#### Scenario: The instructions carry the date rule

- **WHEN** `qctl instructions` runs
- **THEN** its output says qctl follows a note's minute with a comma, not a colon
- **AND** it says not to type the date
- **AND** it says not to rewrite existing note text for this
