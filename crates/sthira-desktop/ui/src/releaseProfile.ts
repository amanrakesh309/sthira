/** Native command enforcement is independent of this build-time presentation flag. */
export function isPublicBeta(): boolean { return import.meta.env.VITE_STHIRA_PUBLIC_BETA === '1'; }
export const betaSettings = new Set(['models', 'workflows', 'appearance', 'home', 'account', 'help', 'vault']);
export const betaTopics = new Set(['capture', 'pages', 'projects', 'projectOverview', 'connections', 'backlinks', 'connectItems', 'fileBrowser', 'models', 'workflowSetup', 'vault', 'shortcuts']);

/** Retain canvas data/implementation while its product use case is deferred. */
export function spatialCanvasEnabled(): boolean { return false; }

export function semanticRetrievalEnabled(): boolean { return import.meta.env.DEV && import.meta.env.VITE_DEV_SEMANTIC_RETRIEVAL === '1' && !isPublicBeta(); }

export function capabilitySetupEnabled(): boolean { return import.meta.env.DEV && import.meta.env.VITE_DEV_CAPABILITY_SETUP === '1' && !isPublicBeta(); }

/** Explicit personal-page speech experiment; never enabled in release/beta renderers. */
export function floatingDictationEnabled(): boolean { return import.meta.env.DEV && import.meta.env.VITE_DEV_FLOATING_DICTATION === '1' && !isPublicBeta(); }
