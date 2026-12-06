SELECT
    g.id AS group_id,
    g.name AS group_name,
    g.image IS NOT NULL AS "has_image!",
    u.id AS inviter_id,
    u.username AS inviter_username,
    u.pfp IS NOT NULL AS "has_pfp!",
    EXISTS (
        SELECT 1
        FROM group_members gm
        WHERE gm.group_id = i.group_id
          AND gm.user_id = $2
    ) AS "is_member!"
FROM invites i
JOIN groups g ON g.id = i.group_id
JOIN users u ON u.id = i.created_by
WHERE i.id = $1
    AND consumed_by IS NULL
