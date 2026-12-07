import type { WorkspaceAnswer } from '../api/workspaceAnswers';
import '../styles/workspace-answers.css';

export function WorkspaceAnswerResult({ answer, onOpenArtifact }: { answer: WorkspaceAnswer; onOpenArtifact: (id: string) => void }) {
  return <div aria-live="polite" className="workspace-answer-result">
    <p className="workspace-answer-attribution">Answer from {answer.model_name} · saved-page excerpts</p>
    {answer.retrieval_notice&&<p className="workspace-answer-attribution">{answer.retrieval_notice}</p>}
    {answer.insufficient_evidence ? <p>I couldn’t find enough saved evidence to answer this. Try a more specific question or save a relevant page first.</p> : answer.claims.map((claim, index) => {
      const source = answer.sources[claim.source_index - 1];
      return <article key={index}><p>{claim.text}</p><blockquote>{claim.quote}</blockquote>{source && <button type="button" className="workspace-answer-link" onClick={() => onOpenArtifact(source.artifact_id)}>{source.title} · version {source.version}</button>}</article>;
    })}
    <p className="workspace-answer-attribution">AI synthesis can be mistaken. Quotes show the evidence used; opening a source shows its current saved version.</p>
  </div>;
}
