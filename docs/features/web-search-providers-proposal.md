# Optional web-search providers

**Owner-approved implementation contract.** Approval covers optional Keenable and Ollama search, reviewed setup and the bounded Research request behavior below. Source implementation and design approval do not establish native, live-provider or research-quality acceptance.

The [product contract](../policies/product.md), [credential contract](provider-credentials.md) and [verification policy](../policies/verification.md) remain authoritative. The permanent product policy records the approved behavior. Fresh execution evidence and outstanding acceptance remain separate.

## Intent and current behavior

Make web research easier to configure with the providers used by Ollama and Rapid, while keeping model inference, search access and owner permission separate. A locally running model does not make hosted search local or unlimited.

Sthira already supports DuckDuckGo HTML, SearXNG, Brave and Tavily. Its fresh-vault primary is DuckDuckGo; an existing nonempty provider catalogue is not reseeded. Static inspection found no Sthira search quota. DuckDuckGo can return upstream throttling or anti-bot challenges. Before this increment, the Research loop could amplify requests by accepting every nonempty model-planned query and searching the raw inquiry again when no results were accumulated. The approved request discipline below bounds that behavior.

Rapid Desktop 1.1.6 source defaults to Keenable and describes DuckDuckGo as a throttled backstop. This identifies a provider difference; it does not establish which provider the owner's installed Rapid app selected. Ollama documents a hosted search API requiring a free account and API key. Both services impose limits; neither should be presented as unlimited.

## Approaches

| Approach | Trade-off | Decision |
| --- | --- | --- |
| Add direct Keenable and Ollama search adapters to Sthira's common provider interface | Reuses Research/Agent permission, fetching, evidence and review paths; needs catalogue and credential compatibility work. | Approved for this increment. |
| Depend on another desktop app's built-in tool orchestration | Couples research to that app's inference/tool loop; Rapid's published API does not document a standalone search endpoint. | Do not depend on it. |
| Owner-operated SearXNG only | Already supported and configurable, but requires operating a service and still faces upstream engine limits. | Retain as an alternative. |

The first increment adds **Keenable public/keyless** and **Ollama hosted search**. Keenable keyed access, provider-managed full-page fetch, new search services and automatic fallback chains are outside this increment.

## Provider adapters and boundaries

| Preset | Persisted type | Request | Credentials |
| --- | --- | --- | --- |
| Keenable | `keenable_public` | `POST https://api.keenable.ai/v1/search/public`, JSON `query` and `max_results`, header `X-Keenable-Title: Sthira` | None; hide the API-key input. |
| Ollama Search | `ollama_search` | `POST https://ollama.com/api/web_search`, JSON `query` and `max_results` | Required Ollama account key, `Authorization: Bearer …`. |

Use the existing 12-second request deadline, cancellation path and requested result bound; clamp Ollama's requested count to its documented maximum of 10. New preset endpoints are fixed to the official HTTPS URLs in this increment. Do not route search to the configured local model base URL, require an Ollama daemon, or invoke Rapid's model endpoint to obtain search.

Normalize provider responses to the existing title, URL and snippet representation. Ollama `content` and Keenable `snippet`/`description` are discovery snippets, not proof of a complete page read. Keenable's `acquired_at` is a crawl/acquisition time, not a publisher date. Validate response shape and safe result URLs before fetching; valid empty results stay distinct from malformed responses.

Use Sthira's existing guarded article fetcher, destination/DNS/redirect checks, size limits, exact quote verification and numbered citations. This increment does not introduce Ollama/Keenable fetch APIs, alter URL-cache freshness, add query caching or treat a cached article as newly fetched. Preserve fetched-at/cache provenance.

## Exact setup and preservation

Within the existing gated **Settings → Web Search Providers** surface, add **Add provider preset** with Keenable and Ollama Search choices. This adds no navigation item and does not widen public-beta renderer, command or MCP gates.

```text
Add provider preset: Keenable
No key required. Search queries go to Keenable over the internet.
Shared limits apply. Review provider privacy details.
After Add: Disabled · Not primary
[Add provider] [Cancel]

Add provider preset: Ollama Search
Requires an Ollama account API key. Queries go to Ollama's hosted service,
including when your selected model runs locally. Provider limits apply.
After Add: Disabled · Not primary
[Add provider] [Cancel]
```

Use stable preset identities. If that identity already exists, show/focus its saved row; do not overwrite its name, endpoint, key reference or flags. Do not automatically add either preset at startup, even to a fresh vault. Existing provider rows and the selected primary stay unchanged.

The owner explicitly saves required configuration, enables the row, uses **Test Search**, and chooses **Set Primary** if wanted. Preserve the current Test Search contract: it uses saved settings, not unsaved form values, and rejects a disabled provider. Testing sends only the owner's entered test query, does not call a model and does not grant future workflow browsing. Show saved/unsaved and disabled states accurately, retaining form input after errors. Adding, saving, enabling or setting primary never runs research.

Keep Ollama keys exclusively in the existing native credential store, bound to vault namespace/path plus provider identity, type and endpoint. Store only opaque references in SQLite. Preserve unchanged keys; mask presence in Settings; retain replacement input on failure; use fresh immutable entries and existing verified-write/transaction cleanup rules. Credential-bearing requests must not forward keys on redirects. No plaintext fallback, key export, raw secret logging or owner-key borrowing for QA.

Keenable's public service receives queries, result information and connection metadata under its published data policy. Link that policy beside setup and disclose that keyless access is cloud search. Do not imply local-only processing, anonymous requests or a fixed retention guarantee. Ollama account/model privacy claims must not be repurposed as an unverified search-specific guarantee.

## Approved Research request discipline

The owner explicitly approved these changes to existing Research behavior, including Agent Research's shared engine path. They remain constrained by the existing web grant, source scope and proposal review rules.

1. Normalize whitespace and compare query keys without case differences; preserve the first query's order/text. Drop empty and duplicate queries. Accept at most three unique planned queries, regardless of model output length.
2. Set a maximum of three actual search calls per research invocation, including any raw-inquiry fallback. The current raw-inquiry fallback may run only after zero results, when no terminal error occurred, it has not already been searched and a call remains in that budget. There is no reserved fourth call. This bounds provider use without relying on model compliance.
3. Stop issuing queries on a rate limit, anti-bot challenge, authentication/configuration error, or disabled/unknown provider. Do not resend the inquiry or switch providers to bypass that result. Preserve previously retrieved valid sources and label the partial search outcome. Other failures retain their classified outcome; they may continue through remaining distinct planned queries within the same bound.
4. Parse standard `Retry-After` delta-seconds or HTTP-date when present. Display a safe retry time/duration with the rate-limit result; malformed or past values must not schedule work. No automatic retry, timer, quota reset claim, background request or provider rotation is added. A later owner-initiated retry starts a new invocation under the same rules.
5. Keep genuine zero results, throttling, challenge, authentication/configuration, timeout/connection, invalid provider response, partial source failure and model failure distinct. Local/model-only fallback remains explicitly labelled; snippets and failed fetches cannot inflate verified source counts.

Retain existing Agent action/source ceilings, cancellation/deadline behavior, local/project scope, saved source identities/versions, proposal review and explicit Apply/Dismiss. A query budget is not an additional Agent tool grant. Ask and Find keep their current saved-content contracts. Selecting a model, template, skill or preset never grants web access. Existing persisted off-by-default web permission and follow-up inheritance remain authoritative.

New run details identify the actual selected search provider, attempted query count, any deduplicated/skipped queries, terminal outcome, partial results and available retry guidance. Record bounded diagnostic metadata through existing run/stage details, not page prose or raw HTTP bodies. Keep producing-model identity separate. Preserve historical receipts; older records with no new fields remain readable and do not gain invented provider claims.

## Data and compatibility

The earlier `search_providers.provider_type` SQL CHECK accepted only the existing types. Add an idempotent, transactional migration that extends it for the two new types while preserving every row, identity, endpoint, timestamps, primary/enabled flags and opaque credential reference. Keep existing schema inventory/index/backup validation consistent; test fresh creation, upgrade, rollback/failure and reopen. Do not rebuild the table by reseeding defaults.

Update strict personal-backup export/import domain validation and supported historical inventory mappings for the new types. New backups must retain provider configuration without exporting secrets; restored vaults require reconnecting path-bound credentials. Unsupported types fail clearly rather than becoming DuckDuckGo. Do not silently reinterpret an Ollama model connection as an Ollama search account. Older binaries are not promised to consume new provider types; document that compatibility boundary.

## Verification before acceptance

Use disposable QA vaults, isolated native app identity/preferences/webview storage and injected credential backends. Never open or seed an owner vault; do not change owner defaults, keys or running services. Keep generated evidence under ignored temporary output or external temporary storage.

| Layer | Required evidence |
| --- | --- |
| Deterministic adapter/engine tests | Requests/headers/result mapping, malformed/empty/partial results, status distinctions, redaction, redirect refusal, required/missing/locked/bad-binding credentials; duplicate and excessive planner output, fallback budget, no repeat after terminal failure, preserved partial sources and cancellation. |
| Database/backup integration | Fresh schema, upgrade/idempotence, exact owner-row preservation, failure rollback, credential references, new-provider backup round-trip, historical compatibility and unknown-type rejection. |
| Component/browser preview | Add-existing prevention, disabled/nonprimary default, saved-versus-unsaved testing, retained input, cloud disclosure, keyboard/focus, truthful error/partial/Retry-After presentation and unchanged draft/model/grant. Browser geometry is separate from JSDOM assertions. |
| Native isolated GUI | Keychain configuration/failure/reopen, explicit enable/test/primary, model-independent dispatch, empty workspace, recovery and saved review/receipt inspection on the candidate build. |
| Live search/model integration | Public Keenable generic query, owner-supplied isolated Ollama key when available, actual Research and Agent source-backed proposal/citation review with local inference; prove no request without its explicit grant. Do not spend paid quota or borrow owner credentials. |

Documentation/source inspection and a standalone public Keenable HTTP 200 probe establish API feasibility only. They do not verify Sthira integration, native setup, credential persistence, authenticated Ollama search, local-model research quality or provider availability over time. No implementation acceptance is claimed here. Keep concrete unverified integration/native issues in `docs/known-limitations.md` until fresh evidence closes them.

## External references

- [Ollama search API](https://docs.ollama.com/capabilities/web-search) and [free tier/rate-limit statement](https://ollama.com/blog/web-search).
- [Rapid Desktop 1.1.6 provider source](https://github.com/raullenchai/Rapid-MLX/blob/rapid-mac-v1.1.6/apps/rapid-mac/Sources/Rapid/Tools/WebSearchProvider.swift), [Rapid HTTP API](https://rapidmlx.com/docs/api) and [harness limits](https://rapidmlx.com/docs/harness).
- [Keenable keyless access](https://docs.keenable.ai/guides/keyless-access), [rate limits](https://docs.keenable.ai/rate-limits) and [data/privacy policy](https://docs.keenable.ai/data-privacy).
- [SearXNG search API](https://docs.searxng.org/dev/search_api.html) and [upstream/limiter context](https://docs.searxng.org/admin/searx.limiter.html).

The builder may settle internal names, parser organization and backwards-compatible optional diagnostic fields. The external setup, privacy disclosures, request bound, permission boundaries, preservation rules and acceptance layers above are the approved product contract.
