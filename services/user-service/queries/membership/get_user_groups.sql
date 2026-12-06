SELECT g.id, g.name, g.image IS NOT NULL AS "has_image!"
FROM groups g
JOIN group_members gm ON gm.group_id = g.id
WHERE gm.user_id = $1
ORDER BY gm.joined_at DESC
