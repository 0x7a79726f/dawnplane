import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { createPinia, setActivePinia } from "pinia";
import { createServer } from "vite";

let server;
let useSession;
let request;
let ApiError;

before(async () => {
    server = await createServer({
        server: { middlewareMode: true, watch: null },
        appType: "custom",
    });
    ({ useSession } = await server.ssrLoadModule("/src/stores/session.ts"));
    ({ request, ApiError } = await server.ssrLoadModule("/src/api/http.ts"));
});

after(() => server?.close());

function result(data) {
    return Response.json({ data });
}

function token(value) {
    return { access_token: value, token_type: "Bearer", expires_in: 60 };
}

function user(id) {
    return {
        id,
        actor_id: id,
        name: id,
        email: `${id}@example.com`,
    };
}

function deferred() {
    let resolve;
    const promise = new Promise((done) => (resolve = done));
    return { promise, resolve };
}

function freshSession(t) {
    const storage = new Map();
    t.mock.method(globalThis, "fetch", async () => {
        assert.fail("Unexpected fetch");
    });
    const previous = Object.getOwnPropertyDescriptor(
        globalThis,
        "sessionStorage",
    );
    Object.defineProperty(globalThis, "sessionStorage", {
        configurable: true,
        value: {
            getItem: (key) => storage.get(key) ?? null,
            setItem: (key, value) => storage.set(key, value),
            removeItem: (key) => storage.delete(key),
        },
    });
    t.after(() => {
        if (previous) {
            Object.defineProperty(globalThis, "sessionStorage", previous);
        } else {
            delete globalThis.sessionStorage;
        }
    });
    setActivePinia(createPinia());
    return useSession();
}

async function authenticate(t, session, id) {
    globalThis.fetch.mock.mockImplementation(async () =>
        result({ ...token(id), user: user(id) }),
    );
    await session.authenticate("login", {
        email: `${id}@example.com`,
        password: "test-password",
    });
}

test("an already aborted request does not refresh or dispatch", async (t) => {
    const session = freshSession(t);
    await assert.rejects(
        session.api("/resource", { signal: AbortSignal.abort() }),
        { name: "AbortError" },
    );
    assert.equal(globalThis.fetch.mock.callCount(), 0);
});

test("aborting during refresh prevents dispatch after refresh", async (t) => {
    const session = freshSession(t);
    const refresh = deferred();
    const controller = new AbortController();
    globalThis.fetch.mock.mockImplementation(async (url) => {
        assert.equal(url, "/api/authentication/refresh?web=true");
        return refresh.promise;
    });
    const pending = session.api("/resource", { signal: controller.signal });
    controller.abort();
    refresh.resolve(result(token("refreshed")));
    await assert.rejects(pending, { name: "AbortError" });
    assert.equal(globalThis.fetch.mock.callCount(), 1);
});

test("an old session's response is rejected after signing in as another user", async (t) => {
    const session = freshSession(t);
    await authenticate(t, session, "alice");
    const old = deferred();
    globalThis.fetch.mock.mockImplementation(async () => old.promise);
    const pending = session.api("/resource");
    await authenticate(t, session, "bob");
    old.resolve(result({ old: true }));
    await assert.rejects(
        pending,
        (error) => error instanceof ApiError && error.status === 401,
    );
    assert.equal(session.user?.id, "bob");
});

test("parallel unauthorized requests share one refresh", async (t) => {
    const session = freshSession(t);
    await authenticate(t, session, "alice");
    let refreshes = 0;
    globalThis.fetch.mock.mockImplementation(async (url, init) => {
        if (url === "/api/authentication/refresh?web=true") {
            refreshes++;
            return result(token("new"));
        }
        if (init.headers.get("authorization") === "Bearer new") {
            return result("retried");
        }
        return new Response(null, { status: 401 });
    });
    assert.deepEqual(
        await Promise.all([session.api("/a"), session.api("/b")]),
        ["retried", "retried"],
    );
    assert.equal(refreshes, 1);
});

test("request errors keep client details but discard server error bodies", async (t) => {
    t.mock.method(globalThis, "fetch", async () =>
        Response.json(
            { errors: [{ message: "  expected error  " }] },
            {
                status: 403,
            },
        ),
    );
    await assert.rejects(request("/failure"), {
        message: "expected error",
        status: 403,
    });
    globalThis.fetch.mock.mockImplementation(
        async () => new Response("  expected text error  ", { status: 400 }),
    );
    await assert.rejects(request("/failure"), {
        message: "expected text error",
        status: 400,
    });
    let canceled = false;
    globalThis.fetch.mock.mockImplementation(
        async () =>
            new Response(
                new ReadableStream({
                    cancel() {
                        canceled = true;
                    },
                }),
                { status: 503 },
            ),
    );
    await assert.rejects(request("/failure"), { status: 503 });
    assert.equal(canceled, true);
});
