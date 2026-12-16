import { isPublicBeta } from '../releaseProfile';
import type { HelpArticleId } from './workspaceHelpArticles';
import type { GoogleSession } from './AccountModal';
import { version } from '../../package.json';

export function AccountDeviceSettings({ session, onOpenAccount, onOpenHelp, onOpenBackups }: {
  session?: GoogleSession | null;
  onOpenAccount?: () => void;
  onOpenHelp?: (article: HelpArticleId) => void;
  onOpenBackups: () => void;
}) {
  return <section className="settings-information" aria-labelledby="account-devices-title">
    <div className="settings-section-header">
      <h3 id="account-devices-title" className="settings-section-title">Account &amp; devices</h3>
      <p className="settings-section-sub">Understand what stays on this device and what sign-in does.</p>
    </div>
    <div className="settings-info-block">
      <h4>Your personal workspace</h4>
      <p>Your pages and projects are stored in this device's vault. No account is required for personal capture, editing or backup.</p>
    </div>
    <div className="settings-info-block">
      <h4>Google sign-in</h4>
      <p>Google is the only sign-in provider currently implemented, with one active account on this installation. It does not connect Gmail, read your inbox or automatically upload your personal vault.</p>
      <p>{isPublicBeta() ? 'Team sign-in and collaboration are deferred in this personal beta.' : 'In a configured development build, sign-in provides access to shared workspaces where you have membership. Shared content stays separate from your personal vault.'}</p>
      {!isPublicBeta() && <>
        {session?.status === 'signedIn' && <p>Signed in as <strong>{session.email}</strong>.</p>}
        <p>To switch accounts, sign out and sign in again. Signing out keeps personal pages. Device sessions manage account access; they do not represent synced personal vaults.</p>
        {onOpenAccount && <button type="button" className="settings-btn-secondary" onClick={onOpenAccount}>Manage Google account &amp; sessions</button>}
      </>}
    </div>
    <div className="settings-info-block">
      <h4>Another device</h4>
      <p><strong>Personal automatic sync is not available.</strong> Signing in elsewhere does not copy your personal pages, projects or model keys.</p>
      <p>You can transfer a personal backup and restore it into a new empty folder on another supported device. This copies a snapshot: later edits stay separate, and existing vaults are not merged. Re-enter provider keys on the destination.</p>
      <div className="settings-info-actions">
        <button type="button" className="settings-btn-secondary" onClick={onOpenBackups}>Open backup &amp; restore</button>
        {onOpenHelp && <button type="button" className="settings-btn-secondary" onClick={() => onOpenHelp('accounts')}>Read account &amp; device guide</button>}
      </div>
    </div>
  </section>;
}

export function HelpUpdatesSettings({ onOpenHelp, onStartFirstUse }: { onOpenHelp?: (article?: HelpArticleId) => void; onStartFirstUse?: () => void }) {
  return <section className="settings-information" aria-labelledby="help-updates-title">
    <div className="settings-section-header">
      <h3 id="help-updates-title" className="settings-section-title">Help &amp; updates</h3>
      <p className="settings-section-sub">Sthira {version} · {isPublicBeta() ? 'Personal beta candidate' : 'Development build'}</p>
    </div>
    {!isPublicBeta() && onStartFirstUse && <div className="settings-info-block"><h4>Turn project evidence into a finished document</h4><p>Connect a model, choose saved project pages, and review a technical case study or performance self-review before saving or exporting it. Opening the guide starts no AI work.</p><button type="button" className="settings-btn-secondary" onClick={onStartFirstUse}>Create a case study or self-review</button></div>}
    <div className="settings-info-block">
      <h4>Documentation on this device</h4>
      <p>{isPublicBeta() ? 'The user guide covers capture, projects, privacy, backups and moving to another device. AI workflows are deferred in this tester beta.' : 'The user guide covers capture, project outcomes, model privacy, backups, accounts and moving to another device.'} It is bundled with Sthira and works offline.</p>
      <div className="settings-info-actions">
        {onOpenHelp && <><button type="button" className="settings-btn-secondary" onClick={() => onOpenHelp('documentation')}>Read user guide</button>
        <button type="button" className="settings-btn-secondary" onClick={() => onOpenHelp()}>Search Help</button></>}
      </div>
    </div>
    <div className="settings-info-block">
      <h4>What's new</h4>
      <p>Read the changelog for additions, fixes, current limits and features deferred from the personal beta. Release notes describe the candidate; they do not mean a public release is approved.</p>
      {onOpenHelp && <button type="button" className="settings-btn-secondary" onClick={() => onOpenHelp('changelog')}>Open changelog</button>}
    </div>
  </section>;
}
