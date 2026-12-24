# The Ruby part of the comparison, with the commands of ../src/main.rs.
#
#   ruby benchmark.rb clean <library> <from> <to>   sanitize the drawings of a directory into another
#   ruby benchmark.rb time <library> <from>         print how long it takes, once they are in memory

require 'fileutils'
require 'loofah'

command, library, from, to = ARGV

# It has SVG's elements and attributes on its own list.
sanitize = { 'loofah' => ->(svg) { Loofah.html5_fragment(svg).scrub!(:prune).to_s } }.fetch(library)
clean = lambda do |svg|
  sanitize.call(svg)
rescue StandardError
  ''
end

paths = Dir.glob(File.join(from, '*.svg')).sort
drawings = paths.map { |path| File.read(path, encoding: 'UTF-8').scrub }

if command == 'clean'
  FileUtils.mkdir_p(to)
  paths.zip(drawings) do |path, svg|
    result = clean.call(svg)
    File.write(File.join(to, File.basename(path)), result) unless result.empty?
  end
  exit
end

now = -> { Process.clock_gettime(Process::CLOCK_MONOTONIC) }
round = lambda do
  start = now.call
  drawings.each(&clean)
  now.call - start
end

# The best of the rounds that fit in three seconds, after one to warm up.
best = round.call
start = now.call
best = [best, round.call].min while now.call - start < 3
size = drawings.sum(&:bytesize)
puts format('%.1f MB/s, %.1f µs a drawing', size / 1e6 / best, best * 1e6 / drawings.size)
