# Ask your workspace (development)

On Home, choose **Ask** from the workflow dropdown, choose a model and optionally restrict **Sources** to one personal project, then submit your question. Capture remains the default. Alternatively, open global Search and choose **Ask your workspace**. Choose an enabled model, ask a question about saved personal pages, and select **Ask saved pages**. Enable **Document chat & workspace answers** in Settings → Workflows first. Find remains available without a model.

Sthira retrieves up to six matching saved-page passages (up to 4,000 characters each) using local keyword relevance, then sends those passages and the question to the displayed model. A configured cloud model receives those excerpts; choosing a local model keeps generation on its configured local server. This feature does not browse the web, run tools, read unsaved drafts, or create pages.

Each returned claim includes a verbatim evidence quote and a link to the exact saved page identity and version used. Quotes must match the supplied passage. This verifies the citation, not the correctness of every interpretation: review the quoted evidence. Contradictions and uncertainty should remain visible. Opening a citation opens the current page, which may have changed since the answer.

If no saved evidence matches, no model call is made. If the source changes during generation, Sthira discards the answer and asks you to retry. Stop, closing Search, switching away from Ask, or resetting the vault discards late results. The question stays available after a stopped/failed attempt while Ask remains open. Answers are transient and have no automatic save action.

This first version searches saved personal notes by lexical relevance, not embeddings. Shared-workspace Ask is unavailable until retrieval enforces shared resource permissions. The capability is excluded from public beta pending scope review.

Home keeps the question after Stop or failure and never creates a page for an answer. Its Sources menu shows the saved-page scope with Web off; unavailable projects require a new explicit selection. Home Ask is hidden in public beta.

## Search and retrieval boundaries

Home's top **Search your knowledge** button, the top-right search on other screens and the global shortcut open the same search dialog. The sidebar no longer duplicates that entry. Find searches saved page names/content and active project names/purposes directly in SQLite, with matching content shown in page previews. It does not search arbitrary disk files, call a model or contact a web service. Imported content becomes searchable when represented as saved pages.

Ask currently reuses the scoped local keyword retrieval from Research: a bounded candidate set is ranked, up to six saved-page passages are supplied to the selected model, and quoted evidence and source versions are checked before returning an answer. This is retrieval-augmented generation, but it is not semantic vector retrieval. Existing embedding storage does not mean this path uses it.

Development **Settings → Search** reports measured local full-text-index coverage and offers an explicit transactional rebuild of that derived index. The maintained FTS index is separate from the current Find/Ask keyword queries; rebuilding it does not generate embeddings or improve semantic matching. Counts are read from the current personal vault, never simulated in browser preview. Web providers remain separately configured below it.

A semantic retrieval follow-up should first unify retrieval consumers, then evaluate scoped chunking, version/model-bound embeddings, hybrid text/vector ranking and retrieval quality against a synthetic relevance set. Preserve source snapshots, deletion/stale checks, quoted evidence and explicit outbound model/web grants throughout. It is not implemented by the preset library.
