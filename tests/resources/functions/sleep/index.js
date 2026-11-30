module.exports = async(context) => {
  await new Promise(resolve => setTimeout(resolve, Number(context.req.body || 0)));
  return context.res.send('OK');
};
