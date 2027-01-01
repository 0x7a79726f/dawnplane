import {
    createRouter,
    createWebHistory,
    type RouteRecordRaw,
} from "vue-router";
import type { ResourceKind, ResourceMode } from "@/resources";
import { useSession } from "@/stores/session";
import Login from "@/pages/Login.vue";
import NotFoundView from "@/pages/NotFoundView.vue";
import ResourceView from "@/pages/ResourceView.vue";
import Signup from "@/pages/Signup.vue";
import WorkspaceView from "@/pages/WorkspaceView.vue";

function resourceRoute(
    path: string,
    kind: ResourceKind,
    mode: ResourceMode,
): RouteRecordRaw {
    return { path, component: ResourceView, props: { kind, mode } };
}

function resourceRoutes(kind: ResourceKind): RouteRecordRaw[] {
    return [
        resourceRoute(kind, kind, "list"),
        resourceRoute(`${kind}/new`, kind, "create"),
        resourceRoute(`${kind}/:recordId`, kind, "detail"),
        resourceRoute(`${kind}/:recordId/edit`, kind, "edit"),
    ];
}

export const router = createRouter({
    history: createWebHistory(),
    routes: [
        {
            path: "/",
            redirect: { name: "organizations" },
            meta: { authenticated: true },
        },
        {
            path: "/login",
            name: "login",
            component: Login,
            meta: { authenticated: false },
        },
        {
            path: "/signup",
            name: "signup",
            component: Signup,
            meta: { authenticated: false },
        },
        {
            path: "/organizations",
            name: "organizations",
            component: WorkspaceView,
            meta: { authenticated: true, workspace: true },
        },
        {
            path: "/organizations/new",
            redirect: { name: "organizations", query: { create: "1" } },
            meta: { authenticated: true },
        },
        {
            path: "/organizations/:organizationId",
            component: WorkspaceView,
            meta: { authenticated: true, workspace: true },
            children: [
                {
                    path: "",
                    redirect: (to) => `${to.path.replace(/\/$/, "")}/projects`,
                },
                resourceRoute("settings", "organizations", "detail"),
                resourceRoute("settings/edit", "organizations", "edit"),
                resourceRoute("projects", "projects", "list"),
                resourceRoute("projects/new", "projects", "create"),
                resourceRoute("projects/:projectId", "projects", "detail"),
                resourceRoute("projects/:projectId/edit", "projects", "edit"),
                {
                    path: "projects/:projectId/tasks",
                    redirect: (to) => to.path.replace(/\/tasks\/?$/, ""),
                },
                resourceRoute(
                    "projects/:projectId/tasks/new",
                    "tasks",
                    "create",
                ),
                resourceRoute(
                    "projects/:projectId/tasks/:recordId",
                    "tasks",
                    "detail",
                ),
                resourceRoute(
                    "projects/:projectId/tasks/:recordId/edit",
                    "tasks",
                    "edit",
                ),
                ...resourceRoutes("agents"),
                ...resourceRoutes("agent-runtimes"),
                ...resourceRoutes("members"),
            ],
        },
        {
            path: "/:pathMatch(.*)*",
            component: NotFoundView,
            meta: { authenticated: true },
        },
    ],
    scrollBehavior: () => ({ top: 0 }),
});

router.beforeEach(async (to) => {
    const session = useSession();
    if (to.meta.authenticated && !session.signedIn) {
        try {
            await session.restore();
        } catch {}
    }
    if (to.meta.authenticated && !session.signedIn) {
        return { name: "login", query: { next: to.fullPath } };
    }
    if (to.meta.authenticated === false && session.signedIn) {
        return { name: "organizations" };
    }
});
