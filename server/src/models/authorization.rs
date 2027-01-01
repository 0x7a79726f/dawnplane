use super::OrganizationRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    OrganizationRead,
    OrganizationManage,
    MemberManage,
    ProjectRead,
    ProjectManage,
    TaskRead,
    TaskManage,
    AgentRead,
    AgentManage,
    AgentRuntimeManage,
    AgentInvoke,
    RunManage,
}

impl OrganizationRole {
    pub fn allows(self, permission: Permission) -> bool {
        use Permission::*;
        matches!(
            (self, permission),
            (
                _,
                OrganizationRead
                    | ProjectRead
                    | ProjectManage
                    | TaskRead
                    | TaskManage
                    | AgentRead
                    | AgentInvoke
            ) | (
                OrganizationRole::Admin | OrganizationRole::Owner,
                OrganizationManage | MemberManage | AgentManage | AgentRuntimeManage | RunManage,
            )
        )
    }

    pub fn can_assign(self, role: OrganizationRole) -> bool {
        match self {
            OrganizationRole::Owner => true,
            OrganizationRole::Admin => role != OrganizationRole::Owner,
            OrganizationRole::Member => false,
        }
    }
}
