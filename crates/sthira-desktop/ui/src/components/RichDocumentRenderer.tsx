import { MediaAsset } from './MediaAsset';
import { mediaId, parseAudioBlock } from '../api/pageMedia';
import React, { useState, useEffect, useMemo, useRef } from 'react';
import ReactMarkdown, { defaultUrlTransform } from 'react-markdown';
import remarkGfm from 'remark-gfm';
import {
  Copy,
  Check,
  Search,
  BookmarkPlus,
  GitCommit,
  Layers,
  Code as CodeIcon,
  Table as TableIcon,
} from 'lucide-react';
import { EpistemicBadge } from './EpistemicBadge';
import { EmbeddedObjectCard, type EmbeddedObjectData } from './objects/EmbeddedObjectCard';
import type { ObjectType } from '../types/sthira';
import type { EntityRef } from '../types/sthira';
import { remarkInternalReferences } from '../editor/internalReferences';
import { entityHref, parseEntityHref } from '../api/connections';
import { plainPageMarkdown } from '../editor/plainPageMarkdown';

export interface RichDocumentRendererProps {
  content: string;
  /** Focus already renders an editable title; suppress only a matching first H1. */
  documentTitle?: string;
  projectId?: string | null;
  objectTypes?: ObjectType[];
  onUpdateContent?: (newContent: string) => void;
  onUpdateObject?: (updated: EmbeddedObjectData) => void;
  onRecordDecision?: (decisionText: string) => void;
  className?: string;
  onOpenEntity?: (entity: EntityRef) => void;
}

// Helper to recursively extract plain text from nested React nodes
function extractText(node: React.ReactNode): string {
  if (node == null) return '';
  if (typeof node === 'string' || typeof node === 'number') return String(node);
  if (Array.isArray(node)) return node.map(extractText).join(' ');
  if (React.isValidElement(node)) {
    return extractText((node.props as { children?: React.ReactNode })?.children);
  }
  return '';
}

// ---------------------------------------------------------------------------
// 1. Interactive Comparison Table Component
// ---------------------------------------------------------------------------
interface InteractiveTableProps {
  children?: React.ReactNode;
}

const InteractiveTable: React.FC<InteractiveTableProps> = ({ children }) => {
  const [filterQuery, setFilterQuery] = useState('');
  const [copied, setCopied] = useState(false);
  const tableRef = useRef<HTMLTableElement>(null);
  const mountedRef = useRef(true);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (copyTimerRef.current) {
        clearTimeout(copyTimerRef.current);
        copyTimerRef.current = null;
      }
    };
  }, []);

  const handleCopyTable = () => {
    if (!tableRef.current) return;
    const rows = Array.from(tableRef.current.querySelectorAll('tr'));
    const tsv = rows
      .map((row) => {
        const cells = Array.from(row.querySelectorAll('th, td'));
        return cells.map((c) => (c.textContent || '').trim()).join('\t');
      })
      .join('\n');

    navigator.clipboard.writeText(tsv).then(() => {
      if (!mountedRef.current) return;
      setCopied(true);
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
      copyTimerRef.current = setTimeout(() => {
        copyTimerRef.current = null;
        if (mountedRef.current) setCopied(false);
      }, 2000);
    });
  };

  return (
    <div
      data-testid="interactive-comparison-table-container"
      className="my-5 rounded-2xl border border-sthira-border bg-sthira-canvas shadow-xs overflow-hidden transition-[border-color,background-color] duration-150"
    >
      {/* Table Header Bar */}
      <div className="flex items-center justify-between px-4 py-2.5 bg-sthira-surface-muted border-b border-sthira-border text-xs">
        <div className="flex items-center gap-2">
          <TableIcon className="w-4 h-4 text-sthira-text-muted" />
          <span className="font-semibold text-sthira-text tracking-tight">
            Comparison Matrix
          </span>
        </div>

        <div className="flex items-center gap-2.5">
          {/* Real-time Search / Filter */}
          <div className="relative flex items-center">
            <Search className="w-3 h-3 absolute left-2 text-sthira-text-muted" />
            <input
              type="text"
              value={filterQuery}
              onChange={(e) => setFilterQuery(e.target.value)}
              placeholder="Filter rows..."
              aria-label="Filter rows"
              className="pl-6 pr-2 py-1 text-[11px] rounded-lg bg-sthira-surface border border-sthira-border-strong text-sthira-text placeholder-sthira-text-subtle focus:outline-none focus:ring-1 focus:ring-emerald-600/50 w-28 sm:w-36 transition-[width,border-color] duration-150"
            />
          </div>

          {/* Copy Table Button */}
          <button
            type="button"
            data-testid="btn-copy-table"
            onClick={handleCopyTable}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-sthira-surface hover:bg-sthira-surface-raised border border-sthira-border-strong text-[11px] font-medium text-sthira-text shadow-2xs transition-colors duration-100 cursor-pointer"
            title="Copy table as tab-delimited text"
          >
            {copied ? (
              <>
                <Check className="w-3 h-3 text-emerald-600 dark:text-emerald-400" />
                <span className="text-emerald-700 dark:text-emerald-300 font-semibold">Copied!</span>
              </>
            ) : (
              <>
                <Copy className="w-3 h-3 text-sthira-text-muted" />
                <span>Copy Table</span>
              </>
            )}
          </button>
        </div>
      </div>

      {/* Styled Responsive Table Body */}
      <div className="overflow-x-auto">
        <table ref={tableRef} className="w-full text-left text-xs border-collapse font-sans">
          {React.Children.map(children, (child, idx) => {
            if (!React.isValidElement(child)) return child;
            const isTbody = idx === 1 || child.type === 'tbody';
            if (isTbody) {
              // Apply row filtering if filterQuery is provided
              const tbodyChildren = React.Children.toArray((child as React.ReactElement<{ children?: React.ReactNode }>).props.children);
              const filteredRows = filterQuery
                ? tbodyChildren.filter((row) => {
                    const rowText = extractText(row).toLowerCase();
                    return rowText.includes(filterQuery.toLowerCase());
                  })
                : tbodyChildren;

              return React.cloneElement(child as React.ReactElement<{ children: React.ReactNode }>, {
                children: filteredRows,
              });
            }
            return child;
          })}
        </table>
      </div>
    </div>
  );
};

// ---------------------------------------------------------------------------
// 2. Interactive Mermaid Diagram Renderer
// ---------------------------------------------------------------------------
interface MermaidBlockProps {
  code: string;
}

const MermaidBlock: React.FC<MermaidBlockProps> = ({ code }) => {
  const [svg, setSvg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isCopied, setIsCopied] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);
  const mountedRef = useRef(true);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (copyTimerRef.current) {
        clearTimeout(copyTimerRef.current);
        copyTimerRef.current = null;
      }
    };
  }, []);

  useEffect(() => {
    let isMounted = true;
    let renderVersion = 0;
    const renderMermaid = async () => {
      const version = ++renderVersion;
      try {
        // Dynamic import wrapper that prevents Vite/Rollup from attempting build-time resolution
        let mermaid: {
          initialize: (config: Record<string, unknown>) => void;
          render: (id: string, text: string) => Promise<{ svg: string }>;
        } | null = null;

        if (typeof window !== 'undefined' && (window as unknown as { mermaid?: typeof mermaid }).mermaid) {
          mermaid = (window as unknown as { mermaid: typeof mermaid }).mermaid;
        } else {
          try {
            const dynamicImport = new Function('specifier', 'return import(specifier)');
            const mod = await dynamicImport('mermaid');
            mermaid = mod?.default || mod;
          } catch {
            mermaid = null;
          }
        }

        if (mermaid && typeof mermaid.render === 'function') {
          const root = document.documentElement;
          const style = getComputedStyle(root);
          const color = (name: string, fallback: string) => style.getPropertyValue(`--sthira-${name}`).trim() || fallback;
          mermaid.initialize({
            startOnLoad: false,
            theme: 'base',
            themeVariables: {
              background: color('canvas', '#FAF8F3'),
              primaryColor: color('surface-muted', '#EFECE4'),
              primaryTextColor: color('text', '#1E201C'),
              primaryBorderColor: color('border-strong', '#8C8A82'),
              lineColor: color('text-muted', '#5C5953'),
              darkMode: root.getAttribute('data-theme') === 'dark',
              fontFamily: 'inherit',
            },
          });
          const id = `mermaid-${Math.random().toString(36).substring(2, 9)}`;
          const { svg: renderedSvg } = await mermaid.render(id, code);
          if (isMounted && version === renderVersion) { setSvg(renderedSvg); setError(null); }
          return;
        }

        // Graceful fallback when mermaid is not available locally
        if (isMounted && version === renderVersion) setSvg(null);
      } catch (err: unknown) {
        if (isMounted && version === renderVersion) setError(err instanceof Error ? err.message : 'Failed to parse Mermaid diagram');
      }
    };

    void renderMermaid();
    const observer = new MutationObserver(() => { void renderMermaid(); });
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme', 'data-palette'] });
    return () => {
      isMounted = false;
      observer.disconnect();
    };
  }, [code]);

  const handleCopyCode = () => {
    navigator.clipboard.writeText(code).then(() => {
      if (!mountedRef.current) return;
      setIsCopied(true);
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
      copyTimerRef.current = setTimeout(() => {
        copyTimerRef.current = null;
        if (mountedRef.current) setIsCopied(false);
      }, 2000);
    });
  };

  return (
    <div
      data-testid="mermaid-diagram-card"
      className="my-5 rounded-2xl border border-sthira-border bg-sthira-canvas shadow-xs overflow-hidden transition-[border-color,background-color] duration-150"
    >
      <div className="flex items-center justify-between px-4 py-2.5 bg-sthira-surface-muted border-b border-sthira-border text-xs">
        <div className="flex items-center gap-2">
          <GitCommit className="w-4 h-4 text-sthira-text-muted" />
          <span className="font-semibold text-sthira-text">
            Visual Diagram (Mermaid)
          </span>
        </div>
        <button
          type="button"
          onClick={handleCopyCode}
          className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-sthira-surface hover:bg-sthira-surface-raised border border-sthira-border-strong text-[11px] font-medium text-sthira-text transition-colors duration-100 cursor-pointer"
        >
          {isCopied ? <Check className="w-3 h-3 text-emerald-600" /> : <Copy className="w-3 h-3 text-sthira-text-muted" />}
          <span>{isCopied ? 'Copied' : 'Copy Source'}</span>
        </button>
      </div>

      <div className="p-6 flex flex-col items-center justify-center min-h-[140px] overflow-x-auto">
        {svg ? (
          <div
            ref={containerRef}
            className="w-full flex justify-center [&>svg]:max-w-full [&>svg]:h-auto"
            dangerouslySetInnerHTML={{ __html: svg }}
          />
        ) : error ? (
          <div className="text-center p-4">
            <span className="text-xs text-amber-700 dark:text-amber-400 font-medium">
              Diagram syntax warning: {error}
            </span>
            <pre className="mt-2 text-[11px] font-mono text-left bg-black/5 dark:bg-white/5 p-3 rounded-lg overflow-x-auto text-sthira-text">
              {code}
            </pre>
          </div>
        ) : (
          /* Graceful Warm Stone Diagram View */
          <div className="w-full max-w-lg p-4 rounded-xl bg-sthira-surface border border-sthira-border flex flex-col gap-3">
            <div className="flex items-center gap-2 pb-2 border-b border-sthira-border text-xs font-semibold text-sthira-text">
              <Layers className="w-3.5 h-3.5 text-purple-600 dark:text-purple-400" />
              <span>Diagram Flowchart</span>
            </div>
            <pre className="text-xs font-mono text-sthira-text leading-relaxed overflow-x-auto whitespace-pre-wrap">
              {code}
            </pre>
          </div>
        )}
      </div>
    </div>
  );
};

// ---------------------------------------------------------------------------
// Main Component: RichDocumentRenderer
// ---------------------------------------------------------------------------
export const RichDocumentRenderer: React.FC<RichDocumentRendererProps> = ({
  content,
  documentTitle,
  projectId: _projectId,
  objectTypes = [],
  onUpdateContent,
  onUpdateObject,
  onRecordDecision,
  className = '',
  onOpenEntity,
}) => {
  // Pre-process: Clean orphaned bullets and tab-separated tables into clean GFM
  const processedContent = useMemo(() => {
    if (!content) return '';
    const rawLines = plainPageMarkdown(content).split('\n');
    const normalizedLines: string[] = [];

    for (let idx = 0; idx < rawLines.length; idx++) {
      const current = rawLines[idx];
      const trimmed = current.trim();

      // Merge orphaned bullets: •\nItem -> • Item
      if ((trimmed === '•' || trimmed === '-' || trimmed === '*') && idx + 1 < rawLines.length) {
        const nextLine = rawLines[idx + 1].trim();
        if (nextLine && !nextLine.startsWith('•') && !nextLine.startsWith('-') && !nextLine.startsWith('#')) {
          normalizedLines.push(`• ${nextLine}`);
          idx++;
          continue;
        }
      }

      // Convert tab-delimited tables into standard Markdown pipe tables
      if (current.includes('\t') && current.split('\t').filter(Boolean).length >= 2) {
        const cells = current.split('\t').map((c) => c.trim()).filter(Boolean);
        normalizedLines.push(`| ${cells.join(' | ')} |`);
        if (normalizedLines.length === 1 || !normalizedLines[normalizedLines.length - 2].startsWith('|')) {
          const divider = `| ${cells.map(() => ':---').join(' | ')} |`;
          normalizedLines.push(divider);
        }
        continue;
      }

      // Normalize inline LaTeX math formulas into standard unicode
      const cleanLine = current
        .replace(/\$\\ge\s*([^$]+)\$/g, '≥ $1')
        .replace(/\$\\le\s*([^$]+)\$/g, '≤ $1')
        .replace(/\$\\approx\s*([^$]+)\$/g, '≈ $1')
        .replace(/\$\\pm\s*([^$]+)\$/g, '± $1')
        .replace(/\$\\times\s*([^$]+)\$/g, '× $1')
        .replace(/\$\\ge\$/g, '≥')
        .replace(/\$\\le\$/g, '≤')
        .replace(/\$\\approx\$/g, '≈');

      normalizedLines.push(cleanLine);
    }

    return normalizedLines.join('\n');
  }, [content]);

  // Checkbox toggle handler in preview
  const handleToggleTask = (taskText: string, currentChecked: boolean) => {
    if (!onUpdateContent || !content) return;
    const lines = content.split('\n');
    const cleanTask = taskText.trim().replace(/^\[[ xX]\]\s*/, '');

    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      if (
        (line.includes('- [ ]') || line.includes('- [x]') || line.includes('- [X]')) &&
        line.toLowerCase().includes(cleanTask.toLowerCase().slice(0, 24))
      ) {
        if (currentChecked) {
          lines[i] = line.replace(/- \[[xX]\]/, '- [ ]');
        } else {
          lines[i] = line.replace(/- \[ \]/, '- [x]');
        }
        onUpdateContent(lines.join('\n'));
        return;
      }
    }
  };

  return (
    <div
      data-testid="rich-document-renderer"
      className={`prose dark:prose-invert max-w-none text-sm text-sthira-text leading-relaxed ${className}`}
    >
      <ReactMarkdown
        remarkPlugins={[remarkGfm,remarkInternalReferences]}
        urlTransform={url => {const entity=parseEntityHref(url);return entity?entityHref(entity):mediaId(url)?url:defaultUrlTransform(url);}}
        components={{
          img: ({src,alt}) => { const id=typeof src==='string' ? mediaId(src) : null;return id ? <MediaAsset id={id} label={alt||'Image'} kind="image" inline/> : <img src={src} alt={alt||''}/>; },
          // -----------------------------------------------------------------
          // 1. Table override -> Interactive Comparison Table
          // -----------------------------------------------------------------
          table: ({ children }) => <InteractiveTable>{children}</InteractiveTable>,
          thead: ({ children }) => (
            <thead className="bg-sthira-canvas border-b border-sthira-border">
              {children}
            </thead>
          ),
          th: ({ children }) => (
            <th className="px-4 py-3 font-bold text-sthira-text text-xs tracking-tight border-r border-sthira-border/50 last:border-r-0">
              {children}
            </th>
          ),
          tbody: ({ children }) => (
            <tbody className="divide-y divide-sthira-border bg-sthira-surface">
              {children}
            </tbody>
          ),
          tr: ({ children }) => (
            <tr className="hover:bg-sthira-surface-raised transition-colors odd:bg-transparent even:bg-sthira-canvas/50">
              {children}
            </tr>
          ),
          td: ({ children }) => (
            <td className="px-4 py-2.5 text-sthira-text text-xs leading-relaxed border-r border-sthira-border/40 last:border-r-0">
              {children}
            </td>
          ),

          // -----------------------------------------------------------------
          // 2. Headings with refined Warm Stone typography
          // -----------------------------------------------------------------
          h1: ({ children, node }) => node?.position?.start.line === 1 && documentTitle?.trim() === extractText(children).trim() ? null : (
            <h1 className="text-2xl sm:text-3xl font-extrabold tracking-tight text-sthira-text mt-8 mb-4 pb-2 border-b border-sthira-border">
              {children}
            </h1>
          ),
          h2: ({ children }) => (
            <h2 className="text-xl sm:text-2xl font-bold tracking-tight text-sthira-text mt-6 mb-3 flex items-center gap-2">
              <span className="w-1.5 h-5 rounded-full bg-emerald-600/70 dark:bg-emerald-400/70" />
              <span>{children}</span>
            </h2>
          ),
          h3: ({ children }) => (
            <h3 className="text-lg font-bold text-sthira-text mt-5 mb-2">
              {children}
            </h3>
          ),
          h4: ({ children }) => (
            <h4 className="text-sm font-bold text-sthira-text mt-4 mb-2 uppercase tracking-wider">
              {children}
            </h4>
          ),

          // -----------------------------------------------------------------
          // 3. Lists & Interactive Task Checklists
          // -----------------------------------------------------------------
          ul: ({ children, className: ulClass }) => {
            const isTaskList = ulClass?.includes('contains-task-list');
            return (
              <ul
                className={`my-3 space-y-1.5 ${
                  isTaskList ? 'list-none pl-0' : 'list-disc pl-5 text-sthira-text'
                }`}
              >
                {children}
              </ul>
            );
          },
          ol: ({ children }) => (
            <ol className="list-decimal pl-5 my-3 space-y-1.5 text-sthira-text">
              {children}
            </ol>
          ),
          li: ({ children, className: liClass }) => {
            const isTaskItem = liClass?.includes('task-list-item');
            if (isTaskItem) {
              // Extract checked status and label
              const childArray = React.Children.toArray(children);
              let checked = false;
              let labelNode: React.ReactNode = children;

              if (React.isValidElement(childArray[0]) && (childArray[0].type === 'input' || (childArray[0].props as { type?: string })?.type === 'checkbox')) {
                checked = Boolean((childArray[0].props as { checked?: boolean })?.checked);
                labelNode = childArray.slice(1);
              }

              const stringContent = typeof labelNode === 'string'
                ? labelNode
                : React.Children.toArray(labelNode)
                    .map((c) => (React.isValidElement(c) ? (c as React.ReactElement<{ children?: React.ReactNode }>).props.children : String(c)))
                    .join(' ')
                    .trim();

              return (
                <li
                  data-testid="interactive-task-item"
                  className="flex items-start gap-2.5 py-1 px-2 -mx-2 rounded-lg hover:bg-sthira-canvas transition-colors group"
                >
                  <input
                    type="checkbox"
                    aria-label={extractText(labelNode).trim() || 'Task'}
                    checked={checked}
                    onChange={() => handleToggleTask(stringContent, checked)}
                    className="mt-1 h-4 w-4 rounded border-sthira-border-strong text-emerald-600 focus:ring-emerald-500 cursor-pointer shrink-0"
                  />
                  <div
                    className={`flex-1 text-xs sm:text-sm leading-relaxed ${
                      checked
                        ? 'line-through text-sthira-text-muted'
                        : 'text-sthira-text'
                    }`}
                  >
                    {labelNode}
                  </div>
                </li>
              );
            }

            return <li className="text-xs sm:text-sm leading-relaxed text-sthira-text">{children}</li>;
          },

          // -----------------------------------------------------------------
          // 4. Blockquotes -> Interactive Epistemic Decision Callout
          // -----------------------------------------------------------------
          blockquote: ({ children }) => {
            // Check if blockquote content contains "Decision:" or "decision"
            const text = extractText(children);
            const isDecision =
              text.toLowerCase().includes('decision:') ||
              text.toLowerCase().includes('trade-off');

            if (isDecision) {
              return (
                <div
                  data-testid="interactive-epistemic-decision-callout"
                  className="rich-decision-callout my-5 p-4 rounded-2xl border-l-4 border-emerald-500 bg-[#EBF2EA] dark:bg-[#1A261D] shadow-2xs flex flex-col sm:flex-row items-start justify-between gap-4 transition-[border-color,background-color] duration-150"
                >
                  <div className="flex-1 space-y-1.5">
                    <div className="flex items-center gap-2">
                      <EpistemicBadge origin="user_recorded" label="Recorded" />
                      <span className="text-[11px] font-bold text-emerald-800 dark:text-emerald-300 uppercase tracking-wider">
                        Architectural Decision
                      </span>
                    </div>
                    <div className="text-xs sm:text-sm text-sthira-text font-medium leading-relaxed italic">
                      {children}
                    </div>
                  </div>

                  {onRecordDecision && (
                    <button
                      type="button"
                      data-testid="btn-add-to-project-decisions"
                      onClick={() => onRecordDecision(text)}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-emerald-700 hover:bg-emerald-800 text-white text-xs font-semibold shadow-2xs transition-colors shrink-0 cursor-pointer"
                      title="Pin and record this decision in Project Epistemic History"
                    >
                      <BookmarkPlus className="w-3.5 h-3.5" />
                      <span>Add to Decisions</span>
                    </button>
                  )}
                </div>
              );
            }

            return (
              <blockquote className="my-4 pl-4 border-l-3 border-sthira-border-strong bg-sthira-canvas/60 py-2 pr-3 rounded-r-xl italic text-xs sm:text-sm text-sthira-text">
                {children}
              </blockquote>
            );
          },

          // -----------------------------------------------------------------
          // 5. Code blocks -> Embedded Objects, Mermaid, or Styled Syntax
          // -----------------------------------------------------------------
          pre: ({ children }) => <>{children}</>,
          code: ({ node: _node, className: codeClass, children, ...props }) => {
            const match = /language-([^\s]+)/.exec(codeClass || '');
            const lang = match ? match[1] : (codeClass || '').replace(/^language-/, '');
            const rawCode = String(children).replace(/\n$/, '');

            if (lang === 'sthira-audio') { const audio=parseAudioBlock(rawCode);if(audio)return <MediaAsset id={audio.id} label={audio.label} kind="audio"/>; }
            // Embedded Custom Object Card Directive: ```sthira-object ... ```
            if (lang === 'sthira-object' || codeClass?.includes('sthira-object')) {
              try {
                const parsed: EmbeddedObjectData = JSON.parse(rawCode);
                const matchedType = objectTypes.find((t) => t.id === parsed.object_type_id);
                return (
                  <div className="my-4 not-prose">
                    <EmbeddedObjectCard
                      data={parsed}
                      objectType={matchedType}
                      onUpdate={onUpdateObject}
                    />
                  </div>
                );
              } catch {
                // Fall back to standard code block on parse failure
              }
            }

            // Mermaid Diagrams Directive: ```mermaid ... ```
            if (lang === 'mermaid') {
              return <MermaidBlock code={rawCode} />;
            }

            // Inline code
            if (!codeClass && !rawCode.includes('\n')) {
              return (
                <code
                  className="px-1.5 py-0.5 rounded-md bg-sthira-surface-muted text-sthira-primary font-mono text-[11px] font-semibold"
                  {...props}
                >
                  {children}
                </code>
              );
            }

            // Multi-line code block
            return (
              <div className="my-4 rounded-xl overflow-hidden border border-sthira-border shadow-2xs not-prose">
                <div className="flex items-center justify-between px-3.5 py-1.5 bg-sthira-surface-muted text-sthira-text-muted text-[10px] font-mono border-b border-sthira-border">
                  <span>{lang || 'code'}</span>
                  <CodeIcon className="w-3 h-3" />
                </div>
                <pre className="p-4 bg-sthira-canvas text-sthira-text font-mono text-xs overflow-x-auto leading-relaxed m-0">
                  <code>{children}</code>
                </pre>
              </div>
            );
          },

          // -----------------------------------------------------------------
          // Horizontal Rules & Inline Formatting
          // -----------------------------------------------------------------
          hr: () => <hr className="my-6 border-t border-sthira-border" />,
          a: ({ href, children }) => {
            const entity = parseEntityHref(href);
            if (entity && onOpenEntity) return <button type="button" className="connection-inline-link" onClick={() => onOpenEntity(entity)}>{children}</button>;
            if (href?.startsWith('sthira:')) {
              return (
                <button
                  type="button"
                  disabled={!entity || !onOpenEntity}
                  className="connection-inline-link"
                  onClick={() => { if (entity && onOpenEntity) onOpenEntity(entity); }}
                >
                  {children}
                </button>
              );
            }
            const isSafeExternal = Boolean(href && /^(https?:|mailto:)/i.test(href));
            return (
              <a
                href={href}
                tabIndex={0}
                target="_blank"
                rel="noopener noreferrer"
                onClick={(event) => {
                  if (isSafeExternal && href) {
                    event.preventDefault();
                    window.open(href, '_blank', 'noopener,noreferrer');
                  }
                }}
                onKeyDown={(event) => {
                  if ((event.key === 'Enter' || event.key === ' ') && isSafeExternal && href) {
                    event.preventDefault();
                    window.open(href, '_blank', 'noopener,noreferrer');
                  }
                }}
                className="text-emerald-700 dark:text-emerald-400 font-medium underline underline-offset-3 hover:opacity-80 transition-opacity focus-visible:outline-2 focus-visible:outline-[var(--sthira-focus)] focus-visible:outline-offset-2 rounded-xs cursor-pointer"
              >
                {children}
              </a>
            );
          },
          strong: ({ children }) => (
            <strong className="font-bold text-sthira-text">{children}</strong>
          ),
          em: ({ children }) => (
            <em className="italic text-sthira-text">{children}</em>
          ),
        }}
      >
        {processedContent}
      </ReactMarkdown>
    </div>
  );
};
