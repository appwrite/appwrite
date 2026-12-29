// Throws, so the runtime prints the error's stack and answers 500: an execution Errors captures.
module.exports = async () => {
  throw new TypeError('Order total is not a number');
};
