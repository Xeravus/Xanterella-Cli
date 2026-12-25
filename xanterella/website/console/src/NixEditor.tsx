import { useLayoutEffect, useRef } from "preact/hooks";
import { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, defaultHighlightStyle, indentOnInput, indentUnit, syntaxHighlighting } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { drawSelection, EditorView, highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
import { nix } from "@replit/codemirror-lang-nix";
import { Vim, vim } from "@replit/codemirror-vim";

const writes = new WeakMap<EditorView, () => void>();
Vim.defineEx("write", "w", cm => writes.get(cm.cm6)?.());

type Props = {
  initial: string;
  label: string;
  active: boolean;
  onEdit: (text: string) => void;
  onSave: () => void;
};

export function NixEditor(props: Props) {
  const parent = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const callbacks = useRef(props);
  callbacks.current = props;

  useLayoutEffect(() => {
    const view = new EditorView({
      parent: parent.current!,
      doc: props.initial,
      extensions: [
        vim({ status: true }), nix(), history(), drawSelection(), lineNumbers(),
        highlightActiveLine(), bracketMatching(), closeBrackets(), indentOnInput(),
        EditorState.tabSize.of(2), indentUnit.of("  "),
        syntaxHighlighting(defaultHighlightStyle),
        keymap.of([...closeBracketsKeymap, indentWithTab, ...defaultKeymap, ...historyKeymap]),
        EditorView.contentAttributes.of({ "aria-label": props.label, spellcheck: "false" }),
        EditorView.updateListener.of(update => {
          if (update.docChanged) callbacks.current.onEdit(update.state.doc.toString());
        }),
      ],
    });
    writes.set(view, () => callbacks.current.onSave());
    editor.current = view;
    return () => {
      writes.delete(view);
      view.destroy();
      editor.current = null;
    };
  }, []);

  useLayoutEffect(() => {
    if (props.active) {
      editor.current?.requestMeasure();
      editor.current?.focus();
    }
  }, [props.active]);

  return <div class="nixEditor" ref={parent} />;
}
