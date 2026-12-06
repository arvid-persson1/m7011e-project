WITH claimed_invite AS (
    UPDATE invites
    SET consumed_at = CURRENT_TIMESTAMP,
        consumed_by = $2
    WHERE id = $1
        AND consumed_at IS NULL
    RETURNING group_id
)
INSERT INTO group_members (group_id, user_id)
SELECT group_id, $2
FROM claimed_invite
