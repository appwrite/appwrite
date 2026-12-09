local held = redis.call('hget', KEYS[1], 'token')

if ARGV[1] == '1' then
    if held then return 0 end
elseif held ~= ARGV[2] then
    return 0
end

redis.call('hset', KEYS[1], 'token', ARGV[3], 'expiresAt', ARGV[4], 'coveredUntil', ARGV[5], 'syncedUntil', ARGV[6])

return 1
