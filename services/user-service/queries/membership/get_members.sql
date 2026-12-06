SELECT
    u.id,
    u.username,
    u.pfp IS NOT NULL AS "has_pfp!",
    gm.role AS "role: Role"
FROM group_members gm
JOIN users u ON u.id = gm.user_id
WHERE gm.group_id = $1
ORDER BY u.username
