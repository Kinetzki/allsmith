import { useCallback, useEffect, useRef } from "react";

/** Tells whether the component is still in sight, for answers that take a while. */
export function useIsThere(): () => boolean {
  const isThere = useRef(false);
  useEffect(() => {
    isThere.current = true;
    return () => void (isThere.current = false);
  }, []);
  return useCallback(() => isThere.current, []);
}
