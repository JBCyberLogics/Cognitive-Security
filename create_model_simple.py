import onnx
from onnx import helper, TensorProto

# Create a simple linear model: features (512) -> scores (2)
# Input
X = helper.make_tensor_value_info('features', TensorProto.FLOAT, [1, 512])

# Output
Y = helper.make_tensor_value_info('scores', TensorProto.FLOAT, [1, 2])

# Weights: 512 x 2 matrix
W = helper.make_tensor('W', TensorProto.FLOAT, [512, 2], 
                       [1.0] * 1024)  # Simple identity-like weights

# Bias: 2 values
B = helper.make_tensor('B', TensorProto.FLOAT, [2], [0.0, 0.0])

# Create MatMul node
matmul_node = helper.make_node('MatMul', ['features', 'W'], ['matmul_out'])

# Create Add node (add bias)
add_node = helper.make_node('Add', ['matmul_out', 'B'], ['scores'])

# Create graph
graph = helper.make_graph([matmul_node, add_node], 'simple_classifier', [X], [Y], [W, B])

# Create model
model = helper.make_model(graph, producer_name='onnx-example')
model.opset_import[0].version = 13

# Save
onnx.save(model, 'c:/Users/Lady-Justice/OneDrive/Desktop/Grypht1/tiny_model.onnx')
print('Model created successfully')
print('Input: features [1, 512]')
print('Output: scores [1, 2]')