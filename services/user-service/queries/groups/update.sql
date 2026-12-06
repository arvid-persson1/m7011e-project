UPDATE groups
SET name = COALESCE($2, name)
WHERE id = $1
