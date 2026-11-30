import { CodeEditor } from "../../components/ui/CodeEditor";
import { useSeed } from "../../lib/seed";
import { useToolState } from "../../lib/toolState";
import { SPLIT_PANES } from "../../lib/splitPanes";

export function HtmlPreviewTool() {
  const seed = useSeed();
  const [input, setInput] = useToolState("input", seed.value);

  return (
    <div className={`${SPLIT_PANES} h-full`}>
      <div className="min-h-0 overflow-hidden">
        <CodeEditor
          value={input}
          onChange={setInput}
          language="html"
          ariaLabel="HTML source"
          placeholder="<h1>Hello</h1>"
        />
      </div>
      <iframe
        title="HTML preview"
        sandbox=""
        srcDoc={input}
        className="h-full w-full bg-white"
      />
    </div>
  );
}
