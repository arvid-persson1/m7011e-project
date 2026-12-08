SELECT id, name, color, emoji, group_id
FROM tasks
WHERE group_id = ANY($1)
ORDER BY name, id
