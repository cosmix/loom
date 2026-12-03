import { useEffect, useRef } from "react";

export function SignedOut() {
  const heading = useRef<HTMLHeadingElement>(null);
  const origin = window.location.origin;
  useEffect(() => {
    heading.current?.focus();
  }, []);
  return (
    <main className="flex h-dvh flex-col items-center justify-center gap-3 px-6 text-center">
      <h1 ref={heading} tabIndex={-1} className="font-display text-xl outline-none">
        You are not signed in.
      </h1>
      <a href={origin} className="max-w-full text-sm wrap-anywhere underline underline-offset-3">
        Open {origin} to sign in.
      </a>
    </main>
  );
}
