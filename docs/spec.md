# Isonomic Editor: specification

This is the specification the code is built against. When code and specification disagree, fix one of them in the same pull request.

| Part | Sections |
|---|---|
| [Scope, rules and layout](spec/foundations.md) | B1. Scope, B2. Rules, B3. Repository layout |
| [Model, store, extensions and commands](spec/model.md) | B4. Document model, B5. Store, transactions, undo, sync, B6. Extension API, B7. Positions and selection, B8. Commands and normalization |
| [Rendering, input and chrome](spec/view.md) | B9. Rendering, B10. Input, B11. Chrome, B15. Accessibility and languages, B16. Performance budgets |
| [Formats](spec/formats.md) | B12. Formats |
| [Live editing](spec/live.md) | B45. Live editing |
| [Host, agents, testing and integration](spec/integration.md) | B13. Host, B14. Agents, B17. Testing, B18. Integration, B19. Limits, B20. Change feed, comments, synced blocks |
| [Extension API, part 1](spec/extension.md) | B23. Block types and registration, B24. Block views, B25. Formats and paste, B26. Commands |
| [Extension API, part 2](spec/extension-host.md) | B27. Limits and faults, B28. Versions, B29. Host |
| [Extension API, mentions](spec/extension-mentions.md) | B29: mentions, dates and page links |
| [Extension API, part 3](spec/extension-plan.md) | B30. Crates, B31. Build plan |
| [Tables, part 1](spec/tables.md) | B32. The table in the model, B33. The replicated form, B34. Operations, B35. Limits |
| [Tables, part 2a](spec/tables-read.md) | B36. Normalization and read rules, reading cells after opening |
| [Tables, part 2](spec/tables-view.md) | B37. Selection, keys and undo, B38. The view, B39. Grips, menus and commands |
| [Tables, part 3](spec/tables-formats.md) | B40. Formats (canonical JSON), B41. Copy and paste, B42. Compatibility, B43. Crates, B44. Build plan |
| [Tables, part 4](spec/tables-text.md) | B40. Formats, continued: Markdown, HTML export and plain text |
| [Embeds, templates and buttons](spec/embeds.md) | B50. Embeds, B51. Templates, B52. Buttons |
| [Synced blocks](spec/synced.md) | B53. Synced blocks |
| [Milestones and risks](spec/plan.md) | B21. Milestones, B22. Risks |
