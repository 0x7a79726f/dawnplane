use super::OrganizationRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    OrganizationRead,
    OrganizationManage,
    MemberManage,
    AgentRead,
    AgentManage,
    AgentRuntimeManage,
    AgentInvoke,
    RunRead,
    RunManage,
}

impl OrganizationRole {
    pub fn allows(self, permission: Permission) -> bool {
        use Permission::*;
        matches!(
            (self, permission),
            (_, OrganizationRead | AgentRead | RunRead | AgentInvoke)
                | (
                    OrganizationRole::Admin | OrganizationRole::Owner,
                    OrganizationManage
                        | MemberManage
                        | AgentManage
                        | AgentRuntimeManage
                        | RunManage,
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
