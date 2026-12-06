UPDATE users
SET pfp = $2,
    pfp_ext = $3
WHERE id = $1
