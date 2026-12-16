WITH updated AS (
    UPDATE group_members
    SET role = $3
    WHERE group_id = $1
        AND user_id = $2
        AND role IS DISTINCT FROM $3
    RETURNING OLD.role
)
INSERT INTO group_role_changes (group_id, user_id, old_role_if_changed)
SELECT $1, $2, role
FROM updated
