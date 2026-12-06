SELECT username, pfp IS NOT NULL AS "has_pfp!"
FROM users
WHERE id = $1
