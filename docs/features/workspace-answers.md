# Ask your workspace (development)

Open global Search and choose **Ask your workspace**. Choose an enabled model, ask a question about saved personal pages, and select **Ask saved pages**. Enable **Document chat & workspace answers** in Settings → Workflows first. Find remains available without a model.

Sthira retrieves up to six matching saved-page passages (up to 4,000 characters each) using local keyword relevance, then sends those passages and the question to the displayed model. A configured cloud model receives those excerpts; choosing a local model keeps generation on its configured local server. This feature does not browse the web, run tools, read unsaved drafts, or create pages.

Each returned claim includes a verbatim evidence quote and a link to the exact saved page identity and version used. Quotes must match the supplied passage. This verifies the citation, not the correctness of every interpretation: review the quoted evidence. Contradictions and uncertainty should remain visible. Opening a citation opens the current page, which may have changed since the answer.

If no saved evidence matches, no model call is made. If the source changes during generation, Sthira discards the answer and asks you to retry. Stop, closing Search, switching away from Ask, or resetting the vault discards late results. The question stays available after a stopped/failed attempt while Ask remains open. Answers are transient and have no automatic save action.

This first version searches saved personal notes by lexical relevance, not embeddings. Shared-workspace Ask is unavailable until retrieval enforces shared resource permissions. The capability is excluded from public beta pending scope review.
