CREATE TABLE group_updates (
    group_id UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    changed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    old_name_if_changed TEXT,
    image_changed BOOLEAN NOT NULL DEFAULT FALSE,
    changed_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE group_leave_events (
    group_id UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    initiated_by UUID REFERENCES users(id) ON DELETE SET NULL,
    occurred_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE group_role_changes (
    group_id UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    old_role_if_changed group_role,
    changed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    changed_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Redundant.

DROP INDEX users_by_username;

-- Foreign keys.

CREATE INDEX groups_by_owner
ON groups(owner);

CREATE INDEX invites_by_group_id
ON invites(group_id);

CREATE INDEX invites_by_created_by
ON invites(created_by);

CREATE INDEX invites_by_consumed_by
ON invites(consumed_by);
