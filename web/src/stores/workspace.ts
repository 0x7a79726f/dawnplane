import type { InjectionKey, Ref } from "vue";
import type { Organization, Role } from "@/api/models";

export interface WorkspaceState {
    organizationId: Readonly<Ref<string>>;
    organizations: Readonly<Ref<Organization[]>>;
    organization: Readonly<Ref<Organization | undefined>>;
    role: Readonly<Ref<Role | undefined>>;
    loading: Readonly<Ref<boolean>>;
    failure: Readonly<Ref<{ title: string; message: string } | undefined>>;
    refresh: () => Promise<void>;
    updateOrganization: (organization: Organization) => void;
}

export const workspaceKey: InjectionKey<WorkspaceState> = Symbol("workspace");
