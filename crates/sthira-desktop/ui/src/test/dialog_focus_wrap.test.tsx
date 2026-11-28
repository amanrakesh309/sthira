import { useRef } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { useDialogFocus } from '../hooks/useDialogFocus';
function Fixture({ preventScrollOnWrap = false }: {preventScrollOnWrap?: boolean}) {
  const panel = useRef<HTMLDivElement>(null);
  useDialogFocus(true, panel, () => {}, { preventScrollOnWrap });
  return <div role="dialog" ref={panel}><button>First control</button><button>Last action</button></div>;
}
describe('dialog focus wrapping', () => {
  it('keeps the fixed dialog rows in place in both wrap directions when opted in', () => {
    render(<Fixture preventScrollOnWrap />);
    const first = screen.getByRole('button', {name:'First control'}), last = screen.getByRole('button', {name:'Last action'});
    const firstFocus = vi.spyOn(first,'focus'), lastFocus = vi.spyOn(last,'focus');
    last.focus();fireEvent.keyDown(last,{key:'Tab'});expect(first).toHaveFocus();expect(firstFocus).toHaveBeenLastCalledWith({preventScroll:true});
    fireEvent.keyDown(first,{key:'Tab',shiftKey:true});expect(last).toHaveFocus();expect(lastFocus).toHaveBeenLastCalledWith({preventScroll:true});
  });
  it('contains native WebKitGTK Shift+Tab when its semantic key is unidentified', () => {
    render(<Fixture preventScrollOnWrap />);const first=screen.getByRole('button',{name:'First control'}),last=screen.getByRole('button',{name:'Last action'});first.focus();
    const event=new KeyboardEvent('keydown',{key:'Unidentified',code:'Tab',shiftKey:true,bubbles:true,cancelable:true});first.dispatchEvent(event);expect(event.defaultPrevented).toBe(true);expect(last).toHaveFocus();
  });
  it('preserves a deliberately remapped printable physical Tab key', () => {
    render(<Fixture preventScrollOnWrap />);const first=screen.getByRole('button',{name:'First control'});first.focus();const event=new KeyboardEvent('keydown',{key:'x',code:'Tab',bubbles:true,cancelable:true});first.dispatchEvent(event);expect(event.defaultPrevented).toBe(false);expect(first).toHaveFocus();
  });
  it('preserves normal focus scrolling for existing dialogs', () => {
    render(<Fixture />);const first=screen.getByRole('button',{name:'First control'}),last=screen.getByRole('button',{name:'Last action'});const focus=vi.spyOn(first,'focus');last.focus();fireEvent.keyDown(last,{key:'Tab'});expect(first).toHaveFocus();expect(focus).toHaveBeenLastCalledWith(undefined);
  });
  it('recovers escaped focus into the fixed dialog without scrolling it', () => {
    render(<Fixture preventScrollOnWrap />);document.body.tabIndex=-1;document.body.focus();const last=screen.getByRole('button',{name:'Last action'});const focus=vi.spyOn(last,'focus');fireEvent.keyDown(document.body,{key:'Tab',shiftKey:true});expect(last).toHaveFocus();expect(focus).toHaveBeenLastCalledWith({preventScroll:true});document.body.removeAttribute('tabindex');
  });
});
