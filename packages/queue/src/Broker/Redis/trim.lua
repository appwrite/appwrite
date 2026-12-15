-- KEYS: failed, the payload of its oldest job. ARGV: that job's pid.
-- The job leaves the failed list together with its payload, and only while it is
-- still the oldest failure, so a retry() that moved it first loses nothing.
local actual = redis.call('TYPE', KEYS[1]).ok
if actual ~= 'none' and actual ~= 'list' then return redis.error_reply('WRONGTYPE queue trim') end
if redis.call('LINDEX', KEYS[1], -1) ~= ARGV[1] then return 0 end
redis.call('RPOP', KEYS[1])
redis.call('DEL', KEYS[2])
return 1
