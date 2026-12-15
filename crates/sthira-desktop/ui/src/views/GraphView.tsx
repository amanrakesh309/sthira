import React, { useState, useEffect, useRef, useCallback, useMemo } from 'react';
import {
  Share2,
  Search,
  SlidersHorizontal,
  Maximize2,
  ExternalLink,
  Info,
  Check,
  RotateCcw,
} from 'lucide-react';
import { getKnowledgeGraph, listObjectTypes } from '../api/ipc';
import type { KnowledgeGraphData, GraphNode, GraphEdge, ObjectType } from '../types/sthira';

interface GraphViewProps {
  onOpenProject: (projectId: string) => void;
  onOpenArtifact: (artifactId: string, projectId?: string) => void;
  onBack: () => void;
}

interface SimNode extends GraphNode {
  x: number;
  y: number;
  vx: number;
  vy: number;
  radius: number;
  cardWidth?: number;
  cardHeight?: number;
}

interface SimEdge extends GraphEdge {
  sourceNode: SimNode;
  targetNode: SimNode;
}

function settleLayout(nodes: SimNode[], edges: SimEdge[], centerX: number, centerY: number) {
  if (nodes.length === 0) return;
  // Bound the pairwise work for large graphs and finish before drawing the first frame.
  const iterations = Math.min(100, Math.floor(1_500_000 / (nodes.length ** 2 + edges.length * 2)));
  for (let step = 0; step < iterations; step++) {
    for (let i = 0; i < nodes.length; i++) {
      const first = nodes[i];
      const gravity = first.kind === 'project' ? 0.0007 : 0.0004;
      first.vx += (centerX - first.x) * gravity;
      first.vy += (centerY - first.y) * gravity;
      for (let j = i + 1; j < nodes.length; j++) {
        const second = nodes[j];
        const dx = second.x - first.x;
        const dy = second.y - first.y;
        const distanceSquared = dx * dx + dy * dy + 1;
        if (distanceSquared >= 450 ** 2) continue;
        const projectGap = first.kind === 'project' || second.kind === 'project';
        const minimumDistance = first.radius + second.radius + (projectGap ? 76 : 35);
        const force = minimumDistance * 45 / (distanceSquared * Math.sqrt(distanceSquared));
        first.vx -= dx * force;
        first.vy -= dy * force;
        second.vx += dx * force;
        second.vy += dy * force;
      }
    }
    for (const { sourceNode: source, targetNode: target, relationship } of edges) {
      const dx = target.x - source.x;
      const dy = target.y - source.y;
      const distance = Math.hypot(dx, dy) || 1;
      const desiredDistance = relationship === 'belongs_to' ? 140 : 180;
      const force = (distance - desiredDistance) * 0.007 / distance;
      source.vx += dx * force;
      source.vy += dy * force;
      target.vx -= dx * force;
      target.vy -= dy * force;
    }
    for (const node of nodes) {
      node.vx *= 0.86;
      node.vy *= 0.86;
      node.x += node.vx;
      node.y += node.vy;
    }
  }
}

export const GraphView: React.FC<GraphViewProps> = ({
  onOpenProject,
  onOpenArtifact,
  onBack,
}) => {
  const [graphData, setGraphData] = useState<KnowledgeGraphData>({ nodes: [], edges: [] });
  const [objectTypes, setObjectTypes] = useState<ObjectType[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Filters
  const [showProjects, setShowProjects] = useState(true);
  const [showPages, setShowPages] = useState(true);
  const [showIdeas, setShowIdeas] = useState(true);
  const [showTasks, setShowTasks] = useState(true);
  const [showSources, setShowSources] = useState(true);
  const [selectedCustomTypes, setSelectedCustomTypes] = useState<Record<string, boolean>>({});
  const [searchQuery, setSearchQuery] = useState('');

  // Selected & Hovered Node
  const [selectedNode, setSelectedNode] = useState<SimNode | null>(null);
  const [hoveredNode, setHoveredNode] = useState<SimNode | null>(null);
  const [zoomScale, setZoomScale] = useState(1);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const minimapCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const simNodesRef = useRef<SimNode[]>([]);
  const simEdgesRef = useRef<SimEdge[]>([]);
  const layoutRef = useRef<{ nodes: SimNode[]; edges: SimEdge[] }>({ nodes: [], edges: [] });
  const redrawRef = useRef(() => {});

  // Viewport transform
  const transformRef = useRef({ x: 0, y: 0, scale: 1 });
  const isPanningRef = useRef(false);
  const panStartRef = useRef({ x: 0, y: 0 });
  const draggedNodeRef = useRef<SimNode | null>(null);

  // Load graph data & registered types from backend
  const loadGraph = useCallback(async () => {
    setIsLoading(true);
    setError(null);
    try {
      const [data, types] = await Promise.all([
        getKnowledgeGraph(),
        listObjectTypes().catch(() => [] as ObjectType[]),
      ]);
      setGraphData(data || { nodes: [], edges: [] });
      setObjectTypes(Array.isArray(types) ? types : []);
    } catch (err: any) {
      console.error('Failed to load knowledge graph', err);
      setError(err?.toString() || 'Failed to load knowledge graph');
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    loadGraph();
  }, [loadGraph]);

  // Global keyboard shortcuts (⌘F / Ctrl+F for search, Escape to clear)
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'f') {
        const activeTag = document.activeElement?.tagName;
        if (activeTag !== 'INPUT' && activeTag !== 'TEXTAREA') {
          e.preventDefault();
          searchInputRef.current?.focus();
        }
      } else if (e.key === 'Escape') {
        if (selectedNode) {
          setSelectedNode(null);
        } else if (searchQuery) {
          setSearchQuery('');
        } else if (onBack) {
          onBack();
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [selectedNode, searchQuery]);

  // Determine visibility of a node based on current filter states
  const isNodeVisible = useCallback(
    (node: GraphNode): boolean => {
      if (node.kind === 'project') return showProjects;
      if (node.kind === 'artifact') return showPages;
      if (node.kind === 'object') {
        const ot = (node.object_type || '').toLowerCase();
        if (ot === 'idea') return showIdeas;
        if (ot === 'todo' || ot === 'task') return showTasks;
        if (ot === 'source' || ot === 'decision') return showSources;
        if (selectedCustomTypes[ot] !== undefined) {
          return selectedCustomTypes[ot];
        }
        return true;
      }
      return true;
    },
    [showProjects, showPages, showIdeas, showTasks, showSources, selectedCustomTypes]
  );

  // Lay out the complete graph once per load so filters only affect visibility.
  useEffect(() => {
    const canvas = canvasRef.current;
    const width = canvas?.clientWidth || 900;
    const height = canvas?.clientHeight || 650;

    const nodesById = new Map<string, SimNode>();
    const graphNodes = [...graphData.nodes].sort((a, b) => a.id.localeCompare(b.id));
    const spread = Math.max(1, Math.sqrt(graphNodes.length / 30));

    // Group items around their projects if possible
    const projectPositions = new Map<string, { x: number; y: number }>();
    const projectNodes = graphNodes.filter((n) => n.kind === 'project');

    projectNodes.forEach((pNode, pIdx) => {
      const angle = (pIdx / projectNodes.length) * 2 * Math.PI - Math.PI / 4;
      const dist = (180 + (pIdx % 3) * 60) * spread;
      projectPositions.set(pNode.id, {
        x: width / 2 + Math.cos(angle) * dist,
        y: height / 2 + Math.sin(angle) * dist,
      });
    });

    graphNodes.forEach((node, idx) => {
      let radius = 24;
      let cardWidth = 180;
      const cardHeight = 42;

      if (node.kind === 'project') {
        radius = 34;
      } else {
        // Approximate card width based on label length
        const labelLen = node.label.length;
        cardWidth = Math.min(240, Math.max(150, labelLen * 7 + 60));
        radius = cardWidth / 2;
      }

      let initX = width / 2;
      let initY = height / 2;

      if (node.kind === 'project') {
        const pos = projectPositions.get(node.id);
        if (pos) {
          initX = pos.x;
          initY = pos.y;
        }
      } else if (node.project_id && projectPositions.has(node.project_id)) {
        const parentPos = projectPositions.get(node.project_id)!;
        const angle = (idx * 1.37) % (2 * Math.PI);
        const dist = (130 + (idx % 3) * 40) * spread;
        initX = parentPos.x + Math.cos(angle) * dist;
        initY = parentPos.y + Math.sin(angle) * dist;
      } else {
        const angle = (idx / graphNodes.length) * 2 * Math.PI;
        const dist = (220 + (idx % 4) * 50) * spread;
        initX = width / 2 + Math.cos(angle) * dist;
        initY = height / 2 + Math.sin(angle) * dist;
      }

      const simNode: SimNode = {
        ...node,
        radius,
        cardWidth,
        cardHeight,
        x: initX,
        y: initY,
        vx: 0,
        vy: 0,
      };

      nodesById.set(node.id, simNode);
    });

    const nodes = Array.from(nodesById.values());
    const edges = graphData.edges.flatMap(edge => {
      const sourceNode = nodesById.get(edge.source);
      const targetNode = nodesById.get(edge.target);
      return sourceNode && targetNode ? [{ ...edge, sourceNode, targetNode }] : [];
    });
    settleLayout(nodes, edges, width / 2, height / 2);
    layoutRef.current = { nodes, edges };
  }, [graphData]);

  useEffect(() => {
    simNodesRef.current = layoutRef.current.nodes.filter(isNodeVisible);
    const visibleIds = new Set(simNodesRef.current.map(node => node.id));
    simEdgesRef.current = layoutRef.current.edges.filter(edge =>
      visibleIds.has(edge.source) && visibleIds.has(edge.target),
    );
    redrawRef.current();
  }, [graphData, isNodeVisible]);

  // Redraw when the graph or viewport changes. An idle graph needs no frames.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let frameId: number | null = null;

    // Helper for rounded rect on canvas with jsdom test environment compatibility
    const drawRoundRect = (
      c: CanvasRenderingContext2D,
      x: number,
      y: number,
      w: number,
      h: number,
      r: number
    ) => {
      if (typeof c.roundRect === 'function') {
        c.beginPath();
        c.roundRect(x, y, w, h, r);
        return;
      }
      if (typeof c.arcTo === 'function') {
        const rad = Math.min(r, w / 2, h / 2);
        c.beginPath();
        c.moveTo(x + rad, y);
        c.arcTo(x + w, y, x + w, y + h, rad);
        c.arcTo(x + w, y + h, x, y + h, rad);
        c.arcTo(x, y + h, x, y, rad);
        c.arcTo(x, y, x + w, y, rad);
        c.closePath();
        return;
      }
      if (typeof c.rect === 'function') {
        c.beginPath();
        c.rect(x, y, w, h);
        c.closePath();
        return;
      }
      if (typeof c.beginPath === 'function') {
        c.beginPath();
        if (typeof c.closePath === 'function') c.closePath();
      }
    };

    const render = () => {
      const root = document.documentElement;
      const isDark = root.classList.contains('dark');
      const style = getComputedStyle(root);
      const color = (name: string, light: string, dark = light) =>
        style.getPropertyValue(`--sthira-${name}`).trim() || (isDark ? dark : light);
      const colors = {
        canvas: color('canvas', '#FAF8F3', '#161714'),
        surface: color('surface', '#FFFFFF', '#1C1D19'),
        raised: color('surface-raised', '#FDFBF7', '#23251F'),
        muted: color('surface-muted', '#F1EEE6', '#292B25'),
        text: color('text', '#1E201C', '#EDEAE2'),
        textMuted: color('text-muted', '#62665D', '#B1B5AB'),
        border: color('border', '#E8E5DC', '#2C2E27'),
        borderStrong: color('border-strong', '#D8D4C8', '#3B4037'),
        primary: color('primary', '#49583D', '#879E78'),
        focus: color('focus', '#6E835C', '#A1BE8B'),
        primaryTint: color('primary-tint', '#EEF1E8', '#283427'),
        paneWash: color('pane-wash', '#D8C6A3', '#566047'),
        hub: color('graph-hub', '#384232', '#2E3829'),
        hubBorder: color('graph-hub-border', '#2A3325', '#4A5B40'),
      };
      const dpr = window.devicePixelRatio || 1;
      const rect = canvas.getBoundingClientRect();
      const rectWidth = rect.width || 900;
      const rectHeight = rect.height || 650;
      const targetWidth = Math.floor(rectWidth * dpr);
      const targetHeight = Math.floor(rectHeight * dpr);

      if (canvas.width !== targetWidth || canvas.height !== targetHeight) {
        canvas.width = targetWidth;
        canvas.height = targetHeight;
      }

      ctx.save();
      ctx.scale(dpr, dpr);
      ctx.clearRect(0, 0, rectWidth, rectHeight);

      // Repaint from current palette tokens without recomputing graph geometry.
      ctx.fillStyle = colors.canvas;
      ctx.fillRect(0, 0, rectWidth, rectHeight);

      const transform = transformRef.current;
      ctx.translate(transform.x, transform.y);
      ctx.scale(transform.scale, transform.scale);

      const nodes = simNodesRef.current;
      const edges = simEdgesRef.current;

      // --- Draw Edges (Organic Bezier Splines) ---
      for (const edge of edges) {
        const s = edge.sourceNode;
        const t = edge.targetNode;

        const isHighlighted =
          (hoveredNode && (s.id === hoveredNode.id || t.id === hoveredNode.id)) ||
          (selectedNode && (s.id === selectedNode.id || t.id === selectedNode.id));

        ctx.save();
        ctx.beginPath();
        ctx.moveTo(s.x, s.y);

        // Smooth organic curved bezier connection
        const dx = t.x - s.x;
        const dy = t.y - s.y;
        const dist = Math.sqrt(dx * dx + dy * dy) || 1;
        const curvature = Math.min(30, dist * 0.14);
        // Keep the bend on the same side relative to the edge's direction.
        const perpX = (-dy / dist) * curvature;
        const perpY = (dx / dist) * curvature;
        const cpX = (s.x + t.x) / 2 + perpX;
        const cpY = (s.y + t.y) / 2 + perpY;

        if (typeof ctx.quadraticCurveTo === 'function') {
          ctx.quadraticCurveTo(cpX, cpY, t.x, t.y);
        } else {
          ctx.lineTo(t.x, t.y);
        }

        const setDash = (dash: number[]) => {
          if (typeof ctx.setLineDash === 'function') {
            ctx.setLineDash(dash);
          }
        };

        if (edge.relationship === 'belongs_to') {
          ctx.strokeStyle = isHighlighted
            ? colors.primary
            : colors.borderStrong;
          ctx.lineWidth = isHighlighted ? 2.5 : 1.4;
          setDash([]);
        } else if (edge.relationship === 'supports') {
          ctx.strokeStyle = isHighlighted ? '#10B981' : (isDark ? '#059669' : '#34D399');
          ctx.lineWidth = isHighlighted ? 2.5 : 1.6;
          setDash([4, 3]);
        } else if (edge.relationship === 'contradicts') {
          ctx.strokeStyle = isHighlighted ? '#EF4444' : '#F87171';
          ctx.lineWidth = isHighlighted ? 2.5 : 1.6;
          setDash([4, 3]);
        } else if (edge.relationship === 'extends') {
          ctx.strokeStyle = isHighlighted ? '#6366F1' : '#818CF8';
          ctx.lineWidth = isHighlighted ? 2.5 : 1.6;
          setDash([5, 3]);
        } else {
          ctx.strokeStyle = isHighlighted ? '#F59E0B' : (isDark ? '#B45309' : '#FBBF24');
          ctx.lineWidth = isHighlighted ? 2.2 : 1.4;
          setDash([3, 3]);
        }
        ctx.stroke();
        setDash([]);

        // Relationship label on non-membership edges
        if (edge.relationship !== 'belongs_to' && (isHighlighted || transform.scale > 0.9)) {
          const edgeMidX = (s.x + t.x + perpX) / 2;
          const edgeMidY = (s.y + t.y + perpY) / 2;
          ctx.font = '10px Inter, system-ui, sans-serif';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'middle';
          const relationshipLabel = edge.relationship.replace(/_/g, ' ');
          const textWidth = ctx.measureText(relationshipLabel).width;

          ctx.fillStyle = colors.surface;
          drawRoundRect(ctx, edgeMidX - textWidth / 2 - 5, edgeMidY - 8, textWidth + 10, 16, 4);
          ctx.fill();
          ctx.strokeStyle = colors.border;
          ctx.lineWidth = 1;
          ctx.stroke();

          ctx.fillStyle = colors.text;
          ctx.fillText(relationshipLabel, edgeMidX, edgeMidY);
        }

        ctx.restore();
      }

      // --- Draw Nodes ---
      const query = searchQuery.trim().toLowerCase();

      for (const node of nodes) {
        const isHovered = hoveredNode?.id === node.id;
        const isSelected = selectedNode?.id === node.id;
        const isMatch = query ? node.label.toLowerCase().includes(query) : true;

        ctx.save();

        if (query && !isMatch) {
          ctx.globalAlpha = 0.25;
        }

        // ==========================================
        // 1. PROJECT HUB NODE RENDERING
        // ==========================================
        if (node.kind === 'project') {
          // Outer soft concentric glowing halo
          const outerHaloRadius = node.radius * 3.1;
          if (typeof ctx.createRadialGradient === 'function') {
            const grad = ctx.createRadialGradient(
              node.x,
              node.y,
              node.radius * 0.7,
              node.x,
              node.y,
              outerHaloRadius
            );
            grad.addColorStop(0, colors.paneWash);
            grad.addColorStop(0.5, colors.primaryTint);
            grad.addColorStop(1, 'transparent');
            ctx.save();
            ctx.globalAlpha *= 0.4;
            ctx.beginPath();
            ctx.arc(node.x, node.y, outerHaloRadius, 0, 2 * Math.PI);
            ctx.fillStyle = grad;
            ctx.fill();
            ctx.restore();
          }

          // Middle concentric ring
          ctx.beginPath();
          ctx.arc(node.x, node.y, node.radius * 1.75, 0, 2 * Math.PI);
          ctx.save();
          ctx.globalAlpha *= 0.45;
          ctx.fillStyle = colors.paneWash;
          ctx.fill();
          ctx.restore();

          // Selection / Hover highlight ring
          if (isSelected || isHovered) {
            ctx.beginPath();
            ctx.arc(node.x, node.y, node.radius + 6, 0, 2 * Math.PI);
            ctx.strokeStyle = isSelected
              ? colors.primary
              : colors.focus;
            ctx.lineWidth = 2;
            ctx.stroke();
          }

          // Core Hub Circle (Forest Sage)
          ctx.beginPath();
          ctx.arc(node.x, node.y, node.radius, 0, 2 * Math.PI);
          ctx.fillStyle = colors.hub;
          ctx.fill();
          ctx.strokeStyle = colors.hubBorder;
          ctx.lineWidth = 2;
          ctx.stroke();

          // Gold folder icon inside hub
          ctx.font = '20px Apple Color Emoji, Segoe UI Emoji, system-ui';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'middle';
          ctx.fillText(node.icon || '📁', node.x, node.y);

          // Project Title below hub
          ctx.font = 'bold 13px Fraunces, "Source Serif 4", Georgia, serif';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'top';
          ctx.fillStyle = colors.text;

          const label = node.label.length > 28 ? node.label.slice(0, 26) + '…' : node.label;
          ctx.fillText(label, node.x, node.y + node.radius + 10);

          // Subtitle / item count
          if (node.item_count !== undefined) {
            ctx.font = '11px Inter, system-ui, sans-serif';
            ctx.fillStyle = colors.textMuted;
            ctx.fillText(
              `${node.item_count} ${node.item_count === 1 ? 'item' : 'items'}`,
              node.x,
              node.y + node.radius + 28
            );
          }
        } else {
          // ==========================================
          // 2. NOTE / PAGE / OBJECT CARD PILL RENDERING
          // ==========================================
          const cardW = node.cardWidth || 170;
          const cardH = node.cardHeight || 42;
          const cardX = node.x - cardW / 2;
          const cardY = node.y - cardH / 2;
          const cardR = 12;

          // Card Shadow
          ctx.shadowColor = isDark ? 'rgba(0, 0, 0, 0.4)' : 'rgba(30, 32, 28, 0.06)';
          ctx.shadowBlur = 8;
          ctx.shadowOffsetY = 2;

          // Card Background
          drawRoundRect(ctx, cardX, cardY, cardW, cardH, cardR);
          ctx.fillStyle = node.kind === 'object' ? colors.raised : colors.surface;
          ctx.fill();

          // Reset shadow
          ctx.shadowColor = 'transparent';

          // Card Border
          ctx.strokeStyle = isSelected
            ? colors.primary
            : isHovered
            ? colors.borderStrong
            : node.kind === 'object'
            ? (node.color || colors.borderStrong)
            : colors.border;
          ctx.lineWidth = isSelected ? 2 : 1;
          ctx.stroke();

          // Left Icon Box
          const iconBoxSize = 26;
          const iconBoxX = cardX + 8;
          const iconBoxY = cardY + (cardH - iconBoxSize) / 2;
          drawRoundRect(ctx, iconBoxX, iconBoxY, iconBoxSize, iconBoxSize, 7);
          ctx.fillStyle = colors.muted;
          ctx.fill();

          // Icon
          ctx.font = '13px Apple Color Emoji, Segoe UI Emoji, system-ui';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'middle';
          ctx.fillText(
            node.icon || (node.kind === 'object' ? '⚖️' : '📄'),
            iconBoxX + iconBoxSize / 2,
            iconBoxY + iconBoxSize / 2
          );

          // Note / Object Label
          ctx.font = '12px Inter, system-ui, sans-serif';
          ctx.textAlign = 'left';
          ctx.textBaseline = 'middle';
          ctx.fillStyle = colors.text;

          const maxTextW = cardW - iconBoxSize - 28;
          let displayLabel = node.label;
          if (ctx.measureText(displayLabel).width > maxTextW) {
            while (displayLabel.length > 3 && ctx.measureText(displayLabel + '…').width > maxTextW) {
              displayLabel = displayLabel.slice(0, -1);
            }
            displayLabel += '…';
          }
          ctx.fillText(displayLabel, cardX + iconBoxSize + 15, cardY + cardH / 2);

          // Draft status amber dot
          if (node.draft_status) {
            ctx.beginPath();
            ctx.arc(cardX + cardW - 8, cardY + 8, 3.5, 0, 2 * Math.PI);
            ctx.fillStyle = '#E8982C';
            ctx.fill();
            ctx.strokeStyle = colors.surface;
            ctx.lineWidth = 1.5;
            ctx.stroke();
          }
        }

        ctx.restore();
      }

      ctx.restore();

      // --- Render Radar Minimap ---
      const minimapCanvas = minimapCanvasRef.current;
      if (minimapCanvas) {
        const mctx = minimapCanvas.getContext('2d');
        if (mctx) {
          const mw = minimapCanvas.width;
          const mh = minimapCanvas.height;
          mctx.clearRect(0, 0, mw, mh);
          if (nodes.length === 0) return;

          // Find bounding box of all nodes
          let minX = Infinity;
          let maxX = -Infinity;
          let minY = Infinity;
          let maxY = -Infinity;

          for (const n of nodes) {
            if (n.x < minX) minX = n.x;
            if (n.x > maxX) maxX = n.x;
            if (n.y < minY) minY = n.y;
            if (n.y > maxY) maxY = n.y;
          }

          const pad = 120;
          minX -= pad;
          maxX += pad;
          minY -= pad;
          maxY += pad;

          const spanX = Math.max(100, maxX - minX);
          const spanY = Math.max(100, maxY - minY);

          const scaleX = mw / spanX;
          const scaleY = mh / spanY;
          const mScale = Math.min(scaleX, scaleY);

          // Minimap background
          mctx.fillStyle = colors.canvas;
          mctx.fillRect(0, 0, mw, mh);

          // Draw node dots
          for (const n of nodes) {
            const mx = (n.x - minX) * mScale;
            const my = (n.y - minY) * mScale;

            mctx.beginPath();
            mctx.arc(mx, my, n.kind === 'project' ? 3.5 : 2, 0, 2 * Math.PI);
            mctx.fillStyle = n.kind === 'project'
              ? colors.primary
              : colors.textMuted;
            mctx.fill();
          }

          // Draw current viewport rectangle
          const vpLeft = (-transform.x / transform.scale - minX) * mScale;
          const vpTop = (-transform.y / transform.scale - minY) * mScale;
          const vpW = (rectWidth / transform.scale) * mScale;
          const vpH = (rectHeight / transform.scale) * mScale;

          mctx.strokeStyle = colors.primary;
          mctx.lineWidth = 1.2;
          mctx.strokeRect(vpLeft, vpTop, vpW, vpH);
        }
      }

    };

    const requestRedraw = () => {
      if (frameId !== null) return;
      frameId = requestAnimationFrame(() => {
        frameId = null;
        render();
      });
    };
    redrawRef.current = requestRedraw;
    const resizeObserver = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(requestRedraw);
    resizeObserver?.observe(canvas);
    const themeObserver = new MutationObserver(requestRedraw);
    themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme', 'data-palette'] });
    window.addEventListener('resize', requestRedraw);
    requestRedraw();

    return () => {
      if (frameId !== null) cancelAnimationFrame(frameId);
      resizeObserver?.disconnect();
      themeObserver.disconnect();
      window.removeEventListener('resize', requestRedraw);
      redrawRef.current = () => {};
    };
  }, [searchQuery, hoveredNode, selectedNode]);

  // Coordinate conversion helper from client to canvas-sim space
  const getCanvasCoords = useCallback((clientX: number, clientY: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const transform = transformRef.current;
    const rawX = clientX - rect.left;
    const rawY = clientY - rect.top;
    return {
      x: (rawX - transform.x) / transform.scale,
      y: (rawY - transform.y) / transform.scale,
    };
  }, []);

  const getNodeAtCoords = useCallback(
    (canvasX: number, canvasY: number): SimNode | null => {
      const nodes = simNodesRef.current;
      for (let i = nodes.length - 1; i >= 0; i--) {
        const node = nodes[i];
        if (node.kind === 'project') {
          const dx = node.x - canvasX;
          const dy = node.y - canvasY;
          if (dx * dx + dy * dy <= (node.radius + 8) * (node.radius + 8)) {
            return node;
          }
        } else {
          const w = node.cardWidth || 170;
          const h = node.cardHeight || 42;
          if (
            Math.abs(canvasX - node.x) <= w / 2 &&
            Math.abs(canvasY - node.y) <= h / 2
          ) {
            return node;
          }
        }
      }
      return null;
    },
    []
  );

  // Mouse interaction handlers
  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const coords = getCanvasCoords(e.clientX, e.clientY);
    const hitNode = getNodeAtCoords(coords.x, coords.y);

    if (hitNode) {
      draggedNodeRef.current = hitNode;
      setSelectedNode(hitNode);
    } else {
      isPanningRef.current = true;
      panStartRef.current = {
        x: e.clientX - transformRef.current.x,
        y: e.clientY - transformRef.current.y,
      };
    }
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const coords = getCanvasCoords(e.clientX, e.clientY);

    if (draggedNodeRef.current) {
      draggedNodeRef.current.x = coords.x;
      draggedNodeRef.current.y = coords.y;
      redrawRef.current();
    } else if (isPanningRef.current) {
      transformRef.current.x = e.clientX - panStartRef.current.x;
      transformRef.current.y = e.clientY - panStartRef.current.y;
      redrawRef.current();
    } else {
      const hitNode = getNodeAtCoords(coords.x, coords.y);
      setHoveredNode(hitNode);
    }
  };

  const handleMouseUp = () => {
    draggedNodeRef.current = null;
    isPanningRef.current = false;
  };

  const handleWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    e.preventDefault();
    const zoomFactor = e.deltaY < 0 ? 1.08 : 0.92;
    const canvas = canvasRef.current;
    if (!canvas) return;

    const rect = canvas.getBoundingClientRect();
    const mouseX = e.clientX - rect.left;
    const mouseY = e.clientY - rect.top;

    const currentScale = transformRef.current.scale;
    const nextScale = Math.min(2.5, Math.max(0.35, currentScale * zoomFactor));

    transformRef.current.x = mouseX - (mouseX - transformRef.current.x) * (nextScale / currentScale);
    transformRef.current.y = mouseY - (mouseY - transformRef.current.y) * (nextScale / currentScale);
    transformRef.current.scale = nextScale;
    setZoomScale(nextScale);
    redrawRef.current();
  };

  const handleDoubleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const coords = getCanvasCoords(e.clientX, e.clientY);
    const hitNode = getNodeAtCoords(coords.x, coords.y);
    if (hitNode) {
      handleNavigateToNode(hitNode);
    }
  };

  const handleNavigateToNode = (node: SimNode) => {
    if (node.kind === 'project') {
      onOpenProject(node.id);
    } else {
      onOpenArtifact(node.id, node.project_id || undefined);
    }
  };

  const resetZoom = () => {
    transformRef.current = { x: 0, y: 0, scale: 1 };
    setZoomScale(1);
    redrawRef.current();
  };

  const zoomIn = () => {
    const next = Math.min(2.5, transformRef.current.scale * 1.25);
    transformRef.current.scale = next;
    setZoomScale(next);
    redrawRef.current();
  };

  const zoomOut = () => {
    const next = Math.max(0.35, transformRef.current.scale * 0.8);
    transformRef.current.scale = next;
    setZoomScale(next);
    redrawRef.current();
  };

  const fitToView = () => {
    const canvas = canvasRef.current;
    const nodes = simNodesRef.current;
    if (!canvas || nodes.length === 0) {
      resetZoom();
      return;
    }

    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;

    for (const n of nodes) {
      if (n.x < minX) minX = n.x;
      if (n.x > maxX) maxX = n.x;
      if (n.y < minY) minY = n.y;
      if (n.y > maxY) maxY = n.y;
    }

    const pad = 80;
    const spanW = Math.max(100, maxX - minX + pad * 2);
    const spanH = Math.max(100, maxY - minY + pad * 2);

    const rect = canvas.getBoundingClientRect();
    const scale = Math.min(2.0, Math.max(0.4, Math.min(rect.width / spanW, rect.height / spanH)));

    const midX = (minX + maxX) / 2;
    const midY = (minY + maxY) / 2;

    transformRef.current = {
      x: rect.width / 2 - midX * scale,
      y: rect.height / 2 - midY * scale,
      scale,
    };
    setZoomScale(scale);
    redrawRef.current();
  };

  const visibleNodes = useMemo(
    () => graphData.nodes.filter(isNodeVisible),
    [graphData.nodes, isNodeVisible]
  );

  const visibleEdges = useMemo(() => {
    const visibleIds = new Set(visibleNodes.map((n) => n.id));
    return graphData.edges.filter(
      (e) => visibleIds.has(e.source) && visibleIds.has(e.target)
    );
  }, [graphData.edges, visibleNodes]);

  const totalVisibleNodes = visibleNodes.length;
  const totalVisibleEdges = visibleEdges.length;

  return (
    <div
      data-testid="graph-view-container"
      className="graph-container"
    >
      {/* 1. Generous Editorial Header */}
      <header className="graph-header">
        <div className="graph-header-art" aria-hidden="true" />

        <div className="graph-header-top">
          <div>
            <div className="graph-eyebrow">Explore Your Knowledge</div>
            <div className="graph-title-row">
              <h1 className="graph-title">Knowledge Graph</h1>
              <div className="graph-stats-chip">
                <Share2 className="w-3.5 h-3.5 text-sthira-primary" />
                <span data-testid="graph-node-count" className="font-semibold text-sthira-text">
                  {totalVisibleNodes}
                </span>{' '}
                nodes
                <span className="text-sthira-text-muted">·</span>
                <span data-testid="graph-edge-count" className="font-semibold text-sthira-text">
                  {totalVisibleEdges}
                </span>{' '}
                edges
              </div>
            </div>
            <p className="graph-subtitle">
              A connected view of your projects, pages, objects and ideas.
            </p>
          </div>
        </div>
      </header>

      {/* 2. Secondary Filter & Search Toolbar */}
      <div className="graph-toolbar" data-guide-target="graph-toolbar">
        {/* Left Filter Pills */}
        <div className="graph-filters-group">
          <span className="graph-filters-label">
            <SlidersHorizontal className="w-3.5 h-3.5" />
            Filters:
          </span>

          <button
            type="button"
            data-testid="filter-projects"
            onClick={() => setShowProjects((prev) => !prev)}
            className={`graph-filter-pill ${showProjects ? 'active-primary' : 'inactive'}`}
          >
            <span>📁</span>
            <span>Projects</span>
            {showProjects && <Check className="w-3 h-3 check-icon" />}
          </button>

          <button
            type="button"
            data-testid="filter-pages"
            onClick={() => setShowPages((prev) => !prev)}
            className={`graph-filter-pill ${showPages ? 'active-secondary' : 'inactive'}`}
          >
            <span>📄</span>
            <span>Pages</span>
            {showPages && <Check className="w-3 h-3 check-icon" />}
          </button>

          <button
            type="button"
            data-testid="filter-ideas"
            onClick={() => setShowIdeas((prev) => !prev)}
            className={`graph-filter-pill ${showIdeas ? 'active-secondary' : 'inactive'}`}
          >
            <span>💡</span>
            <span>Ideas</span>
            {showIdeas && <Check className="w-3 h-3 check-icon" />}
          </button>

          <button
            type="button"
            data-testid="filter-tasks"
            onClick={() => setShowTasks((prev) => !prev)}
            className={`graph-filter-pill ${showTasks ? 'active-secondary' : 'inactive'}`}
          >
            <span>☑️</span>
            <span>Tasks</span>
            {showTasks && <Check className="w-3 h-3 check-icon" />}
          </button>

          <button
            type="button"
            data-testid="filter-sources"
            onClick={() => setShowSources((prev) => !prev)}
            className={`graph-filter-pill ${showSources ? 'active-secondary' : 'inactive'}`}
          >
            <span>🔗</span>
            <span>Sources</span>
            {showSources && <Check className="w-3 h-3 check-icon" />}
          </button>

          {/* Registered Custom Object Types (e.g. Decisions) */}
          {(objectTypes || [])
            .filter((ot) => ot && !['idea', 'todo', 'task'].includes((ot.id || '').toLowerCase()))
            .map((ot) => {
              const isActive = selectedCustomTypes[ot.id.toLowerCase()] ?? true;
              return (
                <button
                  key={ot.id}
                  type="button"
                  onClick={() =>
                    setSelectedCustomTypes((prev) => ({
                      ...prev,
                      [ot.id.toLowerCase()]: !isActive,
                    }))
                  }
                  className={`graph-filter-pill ${isActive ? 'active-secondary' : 'inactive'}`}
                >
                  <span>{ot.icon || '⚖️'}</span>
                  <span>{ot.display_name}</span>
                  {isActive && <Check className="w-3 h-3 check-icon" />}
                </button>
              );
            })}
        </div>

        {/* Right Search & Controls */}
        <div className="graph-actions-group">
          <div className="graph-search-container">
            <Search className="graph-search-icon" />
            <input
              ref={searchInputRef}
              type="text"
              data-testid="graph-search-input"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search nodes..."
              className="graph-search-input"
            />
            <span className="graph-search-shortcut">⌘F</span>
          </div>

          <button
            type="button"
            onClick={fitToView}
            title="Fullscreen View"
            className="graph-btn-icon"
          >
            <Maximize2 className="w-4 h-4" />
          </button>

          <button
            type="button"
            onClick={resetZoom}
            title="Reset View"
            className="graph-btn-icon"
          >
            <RotateCcw className="w-4 h-4" />
          </button>

        </div>
      </div>

      {/* 3. Main Interactive Canvas Viewport */}
      <div className="graph-canvas-wrapper">
        {isLoading ? (
          <div className="absolute inset-0 flex items-center justify-center bg-sthira-canvas/80 z-10 text-xs text-sthira-text-muted">
            Loading knowledge graph...
          </div>
        ) : error ? (
          <div className="absolute inset-0 flex items-center justify-center bg-sthira-canvas z-10 p-6">
            <div className="p-4 rounded-xl bg-red-50 dark:bg-red-950/40 border border-red-200 dark:border-red-900 text-red-700 dark:text-red-300 text-xs max-w-md">
              {error}
            </div>
          </div>
        ) : totalVisibleNodes === 0 ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center text-center p-6 text-sthira-text-muted">
            <Share2 className="w-12 h-12 mb-3 stroke-1 text-sthira-primary" />
            <h3 className="text-sm font-semibold text-sthira-text">No matching graph nodes</h3>
            <p className="text-xs max-w-sm mt-1">
              Adjust your filters or create projects and pages to visualize knowledge relationships.
            </p>
          </div>
        ) : null}

        <canvas
          ref={canvasRef}
          data-testid="graph-canvas"
          onMouseDown={handleMouseDown}
          onMouseMove={handleMouseMove}
          onMouseUp={handleMouseUp}
          onMouseLeave={() => { handleMouseUp(); setHoveredNode(null); }}
          onWheel={handleWheel}
          onDoubleClick={handleDoubleClick}
          className="graph-canvas"
        />

        {/* Floating Selected Node Details Card */}
        {selectedNode && (
          <div className="graph-selected-card sthira-motion-popover">
            <div className="flex items-start justify-between gap-2 mb-2">
              <div className="flex items-center gap-2">
                <span className="text-xl">{selectedNode.icon || (selectedNode.kind === 'project' ? '📁' : '📄')}</span>
                <div>
                  <h4 className="font-bold text-sthira-text line-clamp-1">{selectedNode.label}</h4>
                  <span className="text-[10px] uppercase font-semibold text-sthira-text-muted tracking-wider">
                    {selectedNode.kind === 'object'
                      ? `${selectedNode.object_type || 'object'}`
                      : selectedNode.kind}
                  </span>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setSelectedNode(null)}
                className="text-sthira-text-muted hover:text-sthira-text p-0.5 rounded cursor-pointer"
              >
                ✕
              </button>
            </div>

            {selectedNode.kind === 'project' && selectedNode.item_count !== undefined && (
              <p className="text-sthira-text-muted text-[11px] mb-3">
                This project contains <strong>{selectedNode.item_count}</strong> attached pages and entities.
              </p>
            )}

            {selectedNode.kind !== 'project' && (
              <p className="text-sthira-text-muted text-[11px] mb-3">
                {selectedNode.draft_status
                  ? 'Unfinished draft note ready for continuation.'
                  : 'Synthesized knowledge artifact in workspace.'}
              </p>
            )}

            <button
              type="button"
              data-testid="btn-open-selected-node"
              onClick={() => handleNavigateToNode(selectedNode)}
              className="w-full py-1.5 px-3 rounded-xl bg-sthira-primary hover:bg-sthira-primary-hover text-sthira-on-primary font-semibold text-xs flex items-center justify-center gap-1.5 transition-colors cursor-pointer shadow-xs"
            >
              <span>{selectedNode.kind === 'project' ? 'Open Project' : 'Focus Note'}</span>
              <ExternalLink className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {/* Floating Legend Card (Bottom-Left) */}
        <div className="graph-legend-card hidden sm:block">
          <div className="graph-legend-header">
            <span>Legend</span>
            <Info className="w-3.5 h-3.5 text-sthira-text-muted" />
          </div>
          <div className="graph-legend-row">
            <span className="graph-legend-badge">
              <span>📁</span> Project
            </span>
            <span className="graph-legend-desc">
              A workspace for focused work (e.g., research, build, plan)
            </span>
          </div>
          <div className="graph-legend-row">
            <span className="graph-legend-badge">
              <span>📄</span> Page / Note
            </span>
            <span className="graph-legend-desc">
              Knowledge, research, and content
            </span>
          </div>
          <div className="graph-legend-row">
            <span className="graph-legend-badge">
              <span>⚖️</span> Object
            </span>
            <span className="graph-legend-desc">
              Structured data, decisions, or custom entities
            </span>
          </div>
        </div>

        {/* Viewport Zoom & Minimap Floating Toolbar (Bottom-Right) */}
        <div className="graph-viewport-toolbar">
          <div className="graph-zoom-bar">
            <button
              type="button"
              onClick={zoomOut}
              aria-label="Zoom Out"
              title="Zoom Out"
              className="graph-zoom-btn"
            >
              −
            </button>
            <button
              type="button"
              onClick={resetZoom}
              aria-label="Reset zoom to 100%"
              title="Reset to 100%"
              className="graph-zoom-text"
            >
              {Math.round(zoomScale * 100)}%
            </button>
            <button
              type="button"
              onClick={zoomIn}
              aria-label="Zoom In"
              title="Zoom In"
              className="graph-zoom-btn"
            >
              +
            </button>
          </div>

          <button
            type="button"
            onClick={fitToView}
            title="Fit to View"
            className="graph-fit-btn"
          >
            <Maximize2 className="w-4 h-4" />
          </button>

          {/* Minimap Preview Card */}
          <button
            type="button"
            aria-label="Fit graph using minimap"
            className="graph-minimap"
            title="Minimap Radar View"
            onClick={fitToView}
          >
            <canvas
              ref={minimapCanvasRef}
              width={100}
              height={68}
            />
          </button>
        </div>
      </div>
    </div>
  );
};

export default GraphView;
