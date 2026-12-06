SELECT name, image IS NOT NULL AS "has_image!"
FROM groups
WHERE id = $1
