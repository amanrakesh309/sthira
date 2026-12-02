import { isPublicBeta } from '../releaseProfile';
import homeGuide from '../../../../../docs/features/home-customization.md?raw';
import mediaGuide from '../../../../../docs/features/page-media-and-voice.md?raw';
import userGuide from '../../../../../docs/user-guide.md?raw';
import changelogGuide from '../../../../../CHANGELOG.md?raw';
import betaGuide from '../../../../../docs/features/public-beta.md?raw';
import firstUseGuide from '../../../../../docs/features/first-use.md?raw';
import teamRecoveryGuide from '../../../../../docs/features/shared-workspace-backups.md?raw';
import helpGuide from '../../../../../docs/features/workspace-help.md?raw';
import memoryGuide from '../../../../../docs/features/shared-memory.md?raw';
import migrationGuide from '../../../../../docs/features/migration.md?raw';
import proposalGuide from '../../../../../docs/features/agent-workflow-proposals.md?raw';
import permissionsGuide from '../../../../../docs/features/shared-resource-permissions.md?raw';

export type HelpDestination = 'models' | 'workflows' | 'search' | 'agents' | 'vault' | 'account';

export function helpSection(document: string, heading: string) {
  const lines = document.split(/\r?\n/);
  const start = lines.indexOf(`## ${heading}`);
  if (start < 0) return '';
  const end = lines.findIndex((line, index) => index > start && /^#{1,2} /.test(line));
  return lines.slice(start + 1, end < 0 ? undefined : end).join('\n').trim();
}

function article(title: string, guide = helpGuide, location?: { destination: HelpDestination; label: string }, sections = [title]) {
  return { title, location, markdown: sections.map(name => helpSection(guide, name)).filter(Boolean).join('\n\n') };
}

export const helpArticles = {
  home_customization: {title: 'Customize your Home', location: undefined, markdown:homeGuide.replace(/^# [^\n]+\n+/, '')},
  media: {title: 'Images, audio and voice', location: undefined, markdown:mediaGuide.replace(/^# [^\n]+\n+/, '')},
  documentation: { title: 'Sthira user guide', location: undefined, markdown: userGuide.replace(/^# [^\n]+\n+/, '') },
  accounts: article('Accounts and devices', userGuide, {destination: 'account', label: 'Open Account & devices'}, ['Accounts and devices', 'Move to another device']),
  changelog: { title: "What's new", location: undefined, markdown: changelogGuide.replace(/^# [^\n]+\n+/, '') },
  first_outcome: article('First project outcome', firstUseGuide, undefined, ['Start and resume', 'Choose knowledge', 'Connect a model', 'Review and export', 'Persistence and scope']),
  basics: isPublicBeta() ? article('Personal public beta', betaGuide, undefined, ['Included work','Deferred features','Existing data and recovery']) : article('Workspace basics'),
  pages: article('Pages and tabs'),
  connections: article('References and backlinks'),
  memory: article('Using Memory', memoryGuide, undefined, ['Using Memory', 'Sources and lifecycle']),
  agent: article('Agent, document chat, and tasks'),
  review: article('Review and recovery', proposalGuide),
  research: article('Research and Plan'),
  resume: article('Resume a project'),
  models: isPublicBeta() ? article('Connect a model', betaGuide, {destination:'models',label:'Open AI & Models'}, ['Connect a model']) : article('Set up models and search', helpGuide, { destination: 'models', label: 'Open AI & Models' }),
  import: article('Supported import formats', migrationGuide, { destination: 'vault', label: 'Open Workspace & Data' }, ['Source preparation', 'Receipts, conflicts and recovery']),
  backup: article('Back up and recover your vault'),
  teamRecovery: article('Team backup and recovery', teamRecoveryGuide, undefined, ['Restore into an empty workspace', 'Included content and attribution', 'Excluded data and limits']),
  permissions: article('Sharing projects and pages', permissionsGuide, undefined, ['Using sharing controls', 'Effective permission']),
  troubleshooting: article('Troubleshoot setup and failed runs', helpGuide, { destination: 'workflows', label: 'Open Workflows' }),
  privacy: isPublicBeta() ? article('Privacy and context', betaGuide) : article('Privacy, scope, and sharing'),
  glossary: article('Glossary'),
  shortcuts: article('Keyboard shortcuts'),
  cli: article('External clients', helpGuide, { destination: 'agents', label: 'Open Agent connections' }),
  workspaces: article('Shared workspaces and roles'),
};
export type HelpArticleId = keyof typeof helpArticles;
const betaArticleIds = new Set(['home_customization','media','documentation','accounts','changelog','first_outcome','basics','pages','connections','models','import','backup','privacy','shortcuts']);
export const helpArticleIds = (Object.keys(helpArticles) as HelpArticleId[]).filter(id => !isPublicBeta() || betaArticleIds.has(id));

export function isHelpArticleId(value: string): value is HelpArticleId {
  return Object.prototype.hasOwnProperty.call(helpArticles, value) && (!isPublicBeta() || betaArticleIds.has(value));
}

const articleSources: Record<string, HelpArticleId> = {
  'home-customization.md': 'home_customization',
  'features/home-customization.md': 'home_customization',
  'page-media-and-voice.md': 'media',
  'features/page-media-and-voice.md': 'media',
  'internal-references.md': 'connections',
  'shared-memory.md': 'memory',
  'agent-workflow-proposals.md': 'review',
  'agent-conversations-and-tasks.md': 'agent',
  'synthesis-templates.md': 'research',
  'resume.md': 'resume',
  'workflow-settings.md': 'models',
  'migration.md': 'import',
  'cli-and-mcp.md': 'cli',
  'document-tabs.md': 'pages',
  'docs/user-guide.md': 'documentation',
  'user-guide.md': 'documentation',
  '../CHANGELOG.md': 'changelog',
  'CHANGELOG.md': 'changelog',
  'shared-workspace-backups.md': 'teamRecovery',
  'shared-resource-permissions.md': 'permissions',
};

export function getLinkedHelpArticle(href: string | undefined): HelpArticleId | undefined {
  if (!href) return;
  if (href.startsWith('#help-')) {
    const id = href.slice(6);
    return isHelpArticleId(id) ? id : undefined;
  }
  const id = articleSources[href.split('#')[0]];
  return typeof id === 'string' && isHelpArticleId(id) ? id : undefined;
}
