/**
 * Resolve hook that teaches Node the `@maestro/ui` specifiers.
 *
 * `tsc` resolves them through `paths` and Vite through `resolve.alias`, but the
 * compiled output keeps the bare specifier, so `node --test` needs the same map.
 * Pointing at the compiled tree means the component tests exercise exactly the
 * module the bundler would ship, not a re-import of the sources.
 */

const TARGETS = {
  "@maestro/ui": "../dist-ui/shared/ui/index.js",
  "@maestro/ui/antd": "../dist-ui/shared/ui/antd/index.js",
  "@maestro/ui/maestro": "../dist-ui/shared/ui/maestro/index.js",
};

export async function resolve(specifier, context, nextResolve) {
  const target = TARGETS[specifier];
  if (target === undefined) return nextResolve(specifier, context);
  return { url: new URL(target, import.meta.url).href, shortCircuit: true };
}
