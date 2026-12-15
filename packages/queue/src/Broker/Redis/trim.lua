-- KEYS: failed, the job's payload. ARGV: the job's pid.
-- The payload goes only together with the job's own failed entry, so a retry()
-- that moved the job first loses nothing.
local actual = redis.call('TYPE', KEYS[1]).ok
if actual ~= 'none' and actual ~= 'list' then return redis.error_reply('WRONGTYPE queue trim') end
if redis.call('LREM', KEYS[1], -1, ARGV[1]) == 0 then return 0 end
redis.call('DEL', KEYS[2])
return 1
