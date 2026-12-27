export async function ready(name, check) {
  const deadline = Date.now() + 90_000;
  while (Date.now() < deadline) {
    try {
      if (await check()) return;
    } catch {
      // The service may still be starting its HTTP listener.
    }
    await Bun.sleep(1000);
  }
  throw new Error(`${name} did not become ready. Check docker compose ps and service logs.`);
}

export async function request(url, options = {}) {
  const response = await fetch(url, {
    signal: AbortSignal.timeout(15_000),
    redirect: "error",
    ...options,
  });

  if (!response.ok) {
    const { hostname, pathname } = new URL(url);
    throw new Error(`${hostname}${pathname} returned HTTP ${response.status}`);
  }
  return response;
}
