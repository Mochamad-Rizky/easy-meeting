import { useEffect, useState } from "react";
import { onTranscript, type TranscriptLine } from "./api";
import { applyLine } from "./transcript";

/** Live transcript lines; `max` limits how many are kept. */
export function useTranscript(max: number): [TranscriptLine[], () => void] {
  const [lines, setLines] = useState<TranscriptLine[]>([]);
  useEffect(() => {
    const un = onTranscript((l) => setLines((prev) => applyLine(prev, l, max)));
    return () => {
      un.then((f) => f());
    };
  }, [max]);
  return [lines, () => setLines([])];
}
