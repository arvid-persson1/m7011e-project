WITH deleted AS (
    DELETE FROM group_members
    WHERE group_id = $1
        AND user_id = $2
)
INSERT INTO group_leave_events (group_id, user_id, initiated_by)
VALUES ($1, $2, $3)
